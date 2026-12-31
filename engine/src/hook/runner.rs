//! Orquesta un evento: parsea, corre los guards y renderiza. Nunca falla:
//! todo error degrada a stdout vacío (un exit distinto de 0 bloquearía la herramienta).

use super::evento::{Decision, Entorno, Evento, EventoKind, Harness, combinar};
use super::guards::{
    captura::{barre_si_hay, captura, captura_cierre, centinela_arranque, marca_kb},
    compromiso::compromiso,
    estado_compartido::estado_compartido,
    git_c::git_c,
    index::index,
    recall::{FALLBACK, Fragmentos, compone_claude, reafirmacion, recall_contrato},
    recall_avisos::{GateFallo, gate_pendiente, superpowers},
    regla_cuando::{self, regla_cuando},
    reglas::{
        ResultadoReglas, anota_testigo, engine_stale, plazo_git, registra_skip, resuelve_reglas,
        vencidas,
    },
    search_first::search_first,
    secretos::secretos,
    verify::verify,
    zero_residuo::zero_residuo,
};
use super::journal::{
    borra_centinelas, marca_pendiente, registra_evento, registra_marca, registra_tool, testigo_red,
};
use super::matriz::{GUARDS, Guard, Soporte, soporte};
use super::reflex::registra;
use super::{claude, codex};
use crate::captura::{plazo_hasta, repo_de_disco, repo_de_hasta};
use crate::obsolescencia::formatea_rfc3339_utc;
use crate::state::{Migracion, migra_todo};
use serde_json::{Value, json};
use std::ffi::OsStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// 4 × `additionalContextLimit` (2500 tokens): por encima Codex trunca el contexto por el medio.
const SPILL_BYTES: usize = 10_000;
/// Margen sobre el presupuesto del arranque para que un hilo cuyo git se mató justo al
/// vencer llegue a entregar su parte.
const GRACIA: Duration = Duration::from_millis(300);
/// Lo que se le da al barrido aunque otra pieza haya agotado el presupuesto: abandonado nada
/// más lanzarlo no barrería nunca mientras esa pieza siga lenta.
const MINIMO_BARRIDO: Duration = Duration::from_millis(500);

fn harness_de(nombre: &str) -> Option<Harness> {
    match nombre {
        "claude" => Some(Harness::Claude),
        "codex" => Some(Harness::Codex),
        _ => None,
    }
}

fn render(h: Harness, d: &Decision, ev: &Evento) -> String {
    match h {
        Harness::Claude => claude::render(d, ev),
        Harness::Codex => codex::render(d, ev),
    }
}

/// Corre `f` aislando sus panics: ante uno anota `hook-panic` y devuelve `si_panic`.
fn guarda<T>(nombre: &str, ev: &Evento, en: &Entorno, f: impl FnOnce() -> T, si_panic: T) -> T {
    catch_unwind(AssertUnwindSafe(|| {
        if en.panic_guard.as_deref() == Some(nombre) {
            panic!("EXO_HOOK_PANIC={nombre}");
        }
        // Simula un spawn bloqueado, que ningún deadline de git corta.
        if en.panic_guard.as_deref().is_some_and(|p| {
            p.split(',')
                .any(|g| g.strip_prefix("cuelga:") == Some(nombre))
        }) {
            std::thread::sleep(Duration::from_secs(300));
        }
        f()
    }))
    .unwrap_or_else(|_| {
        registra(en, "hook-panic", ev, nombre);
        si_panic
    })
}

fn corre_guard(g: Guard, ev: &Evento, en: &Entorno) -> Decision {
    guarda(
        g.nombre(),
        ev,
        en,
        || match g {
            Guard::GitC => git_c(ev, en, en.cdpath_definido),
            Guard::ZeroResiduo => zero_residuo(ev, en),
            Guard::Verify => verify(ev, en),
            Guard::SearchFirst => search_first(ev, en),
            Guard::EstadoCompartido => estado_compartido(ev, en),
            Guard::Secretos => secretos(ev, en),
            Guard::ReglaCuando => regla_cuando(ev, en),
            _ => Decision::Allow,
        },
        Decision::Allow,
    )
}

/// Evento vacío para anotar en el reflex-log un fallo previo al parseo:
/// `session_id` queda en "" porque no hay stdin del que sacarlo.
fn evento_vacio(h: Harness) -> Evento {
    Evento {
        harness: h,
        kind: EventoKind::Otro(String::new()),
        session_id: String::new(),
        cwd: String::new(),
        agent_id: String::new(),
        agent_type: String::new(),
        crudo: String::new(),
        tool: None,
        source: String::new(),
        prompt: String::new(),
    }
}

/// Red final: un panic fuera de los guards (parse, render, journal) también
/// degrada a stdout vacío; un exit 101 bloquearía la herramienta.
pub fn ejecutar(
    en: &Entorno,
    harness: &str,
    evento: &str,
    min: Option<&str>,
    stdin: &[u8],
) -> String {
    catch_unwind(AssertUnwindSafe(|| {
        interno(en, harness, evento, min, stdin)
    }))
    .unwrap_or_else(|_| {
        let h = harness_de(harness).unwrap_or(Harness::Claude);
        registra(en, "hook-panic", &evento_vacio(h), "runner");
        String::new()
    })
}

fn interno(en: &Entorno, harness: &str, evento: &str, min: Option<&str>, stdin: &[u8]) -> String {
    if en.panic_guard.as_deref() == Some("runner") {
        panic!("EXO_HOOK_PANIC=runner");
    }
    let Some(h) = harness_de(harness) else {
        return String::new();
    };
    let parseado = match h {
        Harness::Claude => claude::parse(evento, stdin),
        Harness::Codex => codex::parse(evento, stdin),
    };
    let ev = match parseado {
        Ok(ev) => ev,
        Err(_) => {
            registra(en, "hook-error", &evento_vacio(h), "code=parse");
            return String::new();
        }
    };
    let vacio = || render(h, &Decision::Allow, &ev);
    match ev.kind {
        EventoKind::PreToolUse => {
            let ds = GUARDS
                .iter()
                .filter(|g| g.evento() == EventoKind::PreToolUse && **g != Guard::ReglaCuando)
                .filter(|g| !matches!(soporte(**g, h), Soporte::NoSoportado(_)))
                .map(|g| corre_guard(*g, &ev, en))
                .collect();
            // La regla con disparador solo corre si nadie más dice nada: `combinar` tira los
            // avisos ante algo de más rango, y una entrega tapada se habría gastado sin llegar.
            let d = match combinar(ds) {
                Decision::Allow => corre_guard(Guard::ReglaCuando, &ev, en),
                otra => otra,
            };
            render(h, &d, &ev)
        }
        EventoKind::PostToolUse => {
            // Codex no informa del resultado: `ok: null`.
            let ok = (h == Harness::Claude).then_some(true);
            let _ = registra_tool(en, &ev, ok);
            anota_red(en, h, &ev);
            if activo(Guard::MarcaKb, h, &ev) {
                guarda(Guard::MarcaKb.nombre(), &ev, en, || marca_kb(&ev, en), ());
            }
            vacio()
        }
        EventoKind::PostToolUseFailure => {
            let _ = registra_tool(en, &ev, Some(false));
            anota_red(en, h, &ev);
            vacio()
        }
        EventoKind::SessionStart => session_start(en, h, &ev, min),
        EventoKind::Stop => {
            if activo(Guard::Index, h, &ev) {
                guarda(
                    Guard::Index.nombre(),
                    &ev,
                    en,
                    || index(&ev, en),
                    Decision::Allow,
                );
            }
            if activo(Guard::Captura, h, &ev) {
                guarda(Guard::Captura.nombre(), &ev, en, || captura(&ev, en), ());
            }
            vacio()
        }
        EventoKind::SessionEnd => {
            if activo(Guard::CapturaCierre, h, &ev) {
                guarda(
                    Guard::CapturaCierre.nombre(),
                    &ev,
                    en,
                    || captura_cierre(&ev, en),
                    (),
                );
            }
            String::new()
        }
        EventoKind::UserPromptSubmit => user_prompt_submit(en, h, &ev),
        EventoKind::PostCompact => {
            if activo(Guard::MarcaCompact, h, &ev) {
                let _ = registra_evento(en, &ev);
                let _ = registra_marca(en, &ev, "post-compact");
            }
            vacio()
        }
        EventoKind::Otro(_) => vacio(),
    }
}

/// El guard está soportado en `h` y el payload trae los campos de `requiere()`.
fn activo(g: Guard, h: Harness, ev: &Evento) -> bool {
    !matches!(soporte(g, h), Soporte::NoSoportado(_))
        && g.requiere().iter().all(|(campo, valor)| match *campo {
            "source" => ev.source == *valor,
            _ => false,
        })
}

pub(crate) fn kb_de(en: &Entorno) -> Option<PathBuf> {
    en.seams
        .exo_kb
        .clone()
        .or_else(|| crate::kb_desde_config().ok())
}

pub(crate) fn cwd_de(ev: &Evento) -> PathBuf {
    if ev.cwd.is_empty() {
        std::env::current_dir().unwrap_or_default()
    } else {
        PathBuf::from(&ev.cwd)
    }
}

/// `a < b` por semver; si alguno no parsea, no se declara obsoleto.
fn menor(a: &str, b: &str) -> bool {
    match (
        crate::doctor::parse_semver(a),
        crate::doctor::parse_semver(b),
    ) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    }
}

/// Piezas del contexto -> texto. Claude: contrato + avisos con cap y la reafirmación detrás
/// (las reglas las inyecta el mod). Codex: contrato (cap) -> reglas -> reafirmación -> avisos,
/// porque Codex trunca por el medio. Devuelve además los bytes previos al recorte, si hubo.
pub fn ensambla(h: Harness, f: &Fragmentos, cap: usize) -> (String, Option<usize>) {
    if h == Harness::Claude {
        return compone_claude(f, cap);
    }
    let solo_contrato = Fragmentos {
        contrato: f.contrato.clone(),
        ..Fragmentos::default()
    };
    let (mut texto, recortado) = compone_claude(&solo_contrato, cap);
    let mut une = |parte: &str| {
        if parte.is_empty() {
            return;
        }
        if !texto.is_empty() {
            texto.push_str("\n\n");
        }
        texto.push_str(parte);
    };
    une(&f.mapa);
    une(&f.reglas);
    une(&f.apuntes);
    une(f.reafirmacion.trim_start_matches('\n'));
    for a in &f.avisos {
        une(a);
    }
    (texto, recortado)
}

/// `additionalContext` (+ `systemMessage` con los avisos visibles) de SessionStart/UPS.
fn salida_contexto(h: Harness, ev: &Evento, texto: &str, visibles: &[String]) -> String {
    let base = render(h, &Decision::Steer(texto.into()), ev);
    if visibles.is_empty() {
        return base;
    }
    let mut v: Value = serde_json::from_str(&base).unwrap_or_else(|_| json!({}));
    v["systemMessage"] = json!(visibles.join("; "));
    v.to_string()
}

/// Mueve `~/.claude/{reflex-log.jsonl,exo-index.log,reflex-inject-canary}` a la ruta nueva.
fn migra(en: &Entorno, ev: &Evento) {
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    // Sin `:` en el sufijo del nombre de fichero (Windows).
    let ts: String = formatea_rfc3339_utc(epoch)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    for (nombre, m) in migra_todo(&en.rutas.home, &en.rutas, &ts) {
        if let Migracion::Fallo(e) = m {
            registra(en, "state-migrate-failed", ev, &format!("{nombre}: {e}"));
        }
    }
}

/// Corre `f` en su hilo. Lo que puede colgarse no corre en el principal: un `spawn` bloqueado
/// dentro del sistema no lo corta ningún deadline, y al salir el proceso el hilo muere con él.
fn lanza<T: Send + 'static>(
    en: &Entorno,
    ev: &Evento,
    f: impl FnOnce(&Entorno, &Evento) -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = channel();
    let (en, ev) = (en.clone(), ev.clone());
    std::thread::spawn(move || {
        let _ = tx.send(f(&en, &ev));
    });
    rx
}

/// Lo que entregó el hilo de `pieza`, o `None` (con rastro) si venció el presupuesto.
fn recoge<T>(rx: Receiver<T>, hasta: Instant, en: &Entorno, ev: &Evento, pieza: &str) -> Option<T> {
    let r = rx
        .recv_timeout((hasta + GRACIA).saturating_duration_since(Instant::now()))
        .ok();
    if r.is_none() {
        arranque_vencido(en, ev, pieza);
    }
    r
}

fn arranque_vencido(en: &Entorno, ev: &Evento, pieza: &str) {
    registra(en, "arranque-vencido", ev, &format!("pieza={pieza}"));
}

/// Plazo de cada `git` del arranque: el suyo, sin pasar de lo que queda de presupuesto.
fn plazo_arranque(en: &Entorno, hasta: Instant) -> Duration {
    plazo_hasta(Duration::from_secs(en.seams.git_timeout_s), Some(hasta))
}

/// Las reglas del arranque, sin efectos: los pone quien las recibe.
fn reglas_arranque(en: &Entorno, ev: &Evento, kb: &Path, hasta: Instant) -> ResultadoReglas {
    let tope = plazo_git(en).map(|p| p.min(hasta));
    resuelve_reglas(kb, &cwd_de(ev), tope)
}

/// Rastro si las reglas que llegaron se quedaron sin resolver por el presupuesto.
fn anota_reglas_vencidas(en: &Entorno, ev: &Evento, r: &ResultadoReglas, hasta: Instant) {
    if r.reason == "error_engine" && Instant::now() >= hasta {
        arranque_vencido(en, ev, "reglas");
    }
}

fn session_start(en: &Entorno, h: Harness, ev: &Evento, min: Option<&str>) -> String {
    if let Some(min) = min {
        if crate::doctor::parse_semver(min).is_none() {
            registra(en, "hook-error", ev, "code=min");
        } else if menor(VERSION, min) {
            return engine_obsoleto(en, h, ev, min);
        }
    }
    let hasta = Instant::now() + Duration::from_secs(en.seams.arranque_timeout_s);
    // Un `git` que sobreviva al hook no puede sujetar el pipe del que el harness espera EOF.
    #[cfg(windows)]
    super::guards::index::no_hereda_std();
    guarda("migracion", ev, en, || migra(en, ev), ());
    if ev.source == "compact" {
        // El contexto compactado ya no trae las reglas entregadas por disparador.
        borra_centinelas(en, h, &ev.session_id, regla_cuando::CENTINELA);
    }
    // Un fichero: en el hilo principal, que no se pierde con el presupuesto.
    if activo(Guard::CapturaArranque, h, ev) {
        guarda(
            "centinela-captura",
            ev,
            en,
            || centinela_arranque(ev, en),
            (),
        );
    }

    let (uso, uso_err) = en.uso_con_error();
    if let Some(e) = uso_err {
        let e: String = e.chars().take(200).collect();
        registra(en, "uso-config-invalida", ev, &e.replace('\n', " "));
    }
    if let Some(v) = &en.seams.mapa_cap_invalido {
        let v: String = v.chars().take(40).collect();
        registra(en, "mapa-cap-invalido", ev, &format!("EXO_MAPA_CAP={v}"));
    }
    registra(
        en,
        "kb-piezas",
        ev,
        &format!(
            "mapa={} compromiso={} bloqueo={}",
            uso.mapa as u8, uso.compromiso as u8, uso.bloqueo as u8
        ),
    );

    let compact = ev.source == "compact";
    let kb = kb_de(en);
    let mut fr = Fragmentos::default();
    // Avisos para el humano (`systemMessage`); en Codex además van al contexto.
    let mut visibles: Vec<String> = vec![];

    // Lo que puede lanzar `git` corre a la vez, cada pieza en su hilo; el texto se compone
    // después en el orden de siempre.
    let reglas_rx = kb
        .clone()
        .filter(|_| activo(Guard::ReglasTestigo, h, ev) && !compact)
        .map(|kb| {
            lanza(en, ev, move |en, ev| {
                guarda(
                    Guard::ReglasTestigo.nombre(),
                    ev,
                    en,
                    || Some(reglas_arranque(en, ev, &kb, hasta)),
                    None,
                )
            })
        });
    let inyecta_rx = activo(Guard::ReglasInyecta, h, ev).then(|| {
        // Inyecta también con compact: consume la marca si PostCompact la dejó antes.
        if compact && marca_pendiente(en, ev) {
            let _ = registra_marca(en, ev, "post-compact-consumed");
        }
        let kb = kb.clone();
        lanza(en, ev, move |en, ev| {
            guarda(
                Guard::ReglasInyecta.nombre(),
                ev,
                en,
                || kb.map(|kb| reglas_arranque(en, ev, &kb, hasta)),
                None,
            )
        })
    });
    let gate_rx = kb
        .clone()
        .filter(|_| activo(Guard::RecallGatePendiente, h, ev) && !compact)
        .map(|kb| {
            lanza(en, ev, move |en, ev| {
                let plazo = plazo_arranque(en, hasta);
                guarda(
                    Guard::RecallGatePendiente.nombre(),
                    ev,
                    en,
                    || gate_pendiente(&kb, plazo, OsStr::new("git")),
                    Ok(vec![]),
                )
            })
        });
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let apuntes_rx = activo(Guard::RecallContrato, h, ev).then(|| {
        let kb = kb.clone();
        lanza(en, ev, move |en, ev| {
            guarda(
                "apuntes",
                ev,
                en,
                || Some(vista_arranque(en, ev, kb.as_deref(), ahora, hasta)),
                None,
            )
        })
    });

    if activo(Guard::RecallContrato, h, ev) {
        let (contrato, razones) = guarda(
            Guard::RecallContrato.nombre(),
            ev,
            en,
            || recall_contrato(ev, en),
            (FALLBACK.to_string(), vec![]),
        );
        for r in razones {
            registra(en, "recall-fallback", ev, &format!("reason={r}"));
        }
        fr.contrato = contrato;
    }
    if activo(Guard::RecallCompact, h, ev) {
        if !ev.session_id.is_empty() {
            registra(en, "compact", ev, "compact");
        }
        fr.reafirmacion = guarda(
            Guard::RecallCompact.nombre(),
            ev,
            en,
            || reafirmacion(&ev.session_id, en),
            String::new(),
        );
    }
    if activo(Guard::RecallSuperpowers, h, ev) {
        let proyecto = en
            .seams
            .claude_project_dir
            .clone()
            .unwrap_or_else(|| cwd_de(ev));
        let aviso = guarda(
            Guard::RecallSuperpowers.nombre(),
            ev,
            en,
            || superpowers(&en.rutas.home, &proyecto),
            None,
        );
        fr.avisos.extend(aviso);
    }
    // Las reglas primero: pesan más que el gate y los apuntes.
    if let Some(rx) = reglas_rx {
        let r = match recoge(rx, hasta, en, ev, "reglas") {
            Some(r) => r.inspect(|r| anota_reglas_vencidas(en, ev, r, hasta)),
            None => Some(vencidas(&cwd_de(ev))),
        };
        if let Some(r) = r {
            anota_testigo(en, ev, &r);
            visibles.extend(r.avisos);
        }
    }
    if let Some(rx) = inyecta_rx {
        let r = match recoge(rx, hasta, en, ev, "reglas") {
            Some(r) => r.inspect(|r| anota_reglas_vencidas(en, ev, r, hasta)),
            None => Some(vencidas(&cwd_de(ev))),
        };
        let (bloque, avisos) = r.map(|r| anota_inyeccion(en, ev, r)).unwrap_or_default();
        if bloque.is_empty() && fr.contrato == FALLBACK {
            visibles.push(
                "⚠ sin reglas duras: contrato de memoria en modo fallback y ninguna regla resuelta"
                    .into(),
            );
        }
        fr.reglas = bloque;
        visibles.extend(avisos);
    }
    if let Some(rx) = gate_rx {
        match recoge(rx, hasta, en, ev, "gate") {
            Some(Ok(avisos)) => fr.avisos.extend(avisos),
            Some(Err(GateFallo::Vencido)) if Instant::now() >= hasta => {
                arranque_vencido(en, ev, "gate")
            }
            Some(Err(GateFallo::Vencido)) => registra(
                en,
                "gate-timeout",
                ev,
                &format!("deadline={}s", en.seams.git_timeout_s),
            ),
            Some(Err(GateFallo::NoArranca(e))) => {
                registra(en, "gate-git-no-arranca", ev, &format!("error={e:?}"))
            }
            None => {}
        }
    }

    if h == Harness::Codex {
        fr.avisos.extend(visibles.iter().cloned());
    }
    if let Some(rx) = apuntes_rx {
        let vista = match recoge(rx, hasta, en, ev, "apuntes") {
            Some(v) => {
                if v.as_ref().is_some_and(|v| {
                    v.razon.as_deref() == Some("timeout-git") && Instant::now() >= hasta
                }) {
                    arranque_vencido(en, ev, "apuntes");
                }
                v
            }
            // El libro de entregas es el denominador de `exo captura tasa`: también cuenta.
            None => Some(vista_vencida(en, ev)),
        };
        // `None`: los apuntes entraron en pánico y no hay nada que anotar.
        if let Some(vista) = vista {
            fr.apuntes = guarda(
                "entrega",
                ev,
                en,
                || anota_entrega(en, h, ev, ahora, vista),
                String::new(),
            );
        }
    }
    // Último, para que en Codex el mapa se ajuste a lo que queda antes del derrame (`SPILL_BYTES`).
    if uso.mapa
        && let Some(kb) = &kb
    {
        let mut cap = crate::mapa::cap_efectivo(en.seams.mapa_cap, &uso);
        if h == Harness::Codex {
            let base = ensambla(h, &fr, en.seams.bloque_cap).0.len();
            let separador = if base > 0 { 2 } else { 0 };
            cap = cap.min(SPILL_BYTES.saturating_sub(base + separador));
        }
        let r = guarda(
            "mapa",
            ev,
            en,
            || crate::mapa::genera_mapa_o_motivo(kb, cap).map_err(|e| format!("{e:#}")),
            Err("panic".into()),
        );
        match r {
            Ok(Ok(m)) => {
                registra(
                    en,
                    "mapa-emitted",
                    ev,
                    &format!(
                        "bytes={} notas={} truncado={} saltadas={}",
                        m.bloque.len(),
                        m.notas,
                        m.truncado as u8,
                        m.saltadas
                    ),
                );
                fr.mapa = m.bloque.trim_end().to_string();
            }
            Ok(Err(o)) => registra(
                en,
                "mapa-omitido",
                ev,
                &format!("motivo={} cap={cap}", o.motivo()),
            ),
            Err(e) => {
                let e: String = e.chars().take(200).collect();
                registra(
                    en,
                    "mapa-omitido",
                    ev,
                    &format!("motivo=error {}", e.replace('\n', " ")),
                );
            }
        }
    }
    let (texto, recortado) = ensambla(h, &fr, en.seams.bloque_cap);
    if let Some(antes) = recortado {
        registra(
            en,
            "recall-truncated",
            ev,
            &format!("bytes={antes} cap={}", en.seams.bloque_cap),
        );
    }
    if h == Harness::Codex && texto.len() > SPILL_BYTES {
        registra(
            en,
            "context-spill-risk",
            ev,
            &format!("bytes={}", texto.len()),
        );
    }
    // Al final: en Windows un `CreateProcess` atascado aquí retendría los `git` de las piezas.
    if activo(Guard::CapturaArranque, h, ev) {
        let hasta = hasta.max(Instant::now() + MINIMO_BARRIDO);
        let rx = lanza(en, ev, |en, ev| {
            guarda(
                Guard::CapturaArranque.nombre(),
                ev,
                en,
                || barre_si_hay(en, ev),
                (),
            )
        });
        recoge(rx, hasta, en, ev, "barrido");
    }
    salida_contexto(h, ev, &texto, &visibles)
}

/// Vista sin apuntes por lo que el evento y la config ya dicen; `None` si toca entregarlos.
fn vista_sin_entrega(en: &Entorno, ev: &Evento) -> Option<crate::apuntes::Vista> {
    let razon = if ev.source == "compact" {
        "compact"
    } else if !crate::captura::ajustes(en).entrega {
        "desactivada"
    } else {
        return None;
    };
    Some(crate::apuntes::Vista {
        razon: Some(razon.into()),
        ..Default::default()
    })
}

/// Vista de apuntes de sesiones previas para este arranque, con el repo siempre resuelto.
fn vista_arranque(
    en: &Entorno,
    ev: &Evento,
    kb: Option<&Path>,
    ahora: i64,
    hasta: Instant,
) -> crate::apuntes::Vista {
    let cwd = cwd_de(ev);
    let plazo = Duration::from_secs(en.seams.git_timeout_s);
    let mut vista = vista_sin_entrega(en, ev).unwrap_or_else(|| {
        crate::apuntes::para_sesion_hasta(
            kb,
            &cwd,
            &ev.session_id,
            ahora,
            plazo,
            Some(hasta),
            crate::captura::ajustes(en).entrega_cierre,
        )
    });
    if vista.repo.is_none() {
        vista.repo = Some(repo_de_hasta(&cwd, plazo, Some(hasta)).nombre);
    }
    vista
}

/// Lo que se anota si los apuntes no llegan: sin lanzar procesos.
fn vista_vencida(en: &Entorno, ev: &Evento) -> crate::apuntes::Vista {
    let cwd = cwd_de(ev);
    let mut vista = vista_sin_entrega(en, ev).unwrap_or_else(|| crate::apuntes::Vista {
        razon: Some("vencido".into()),
        ..Default::default()
    });
    vista.repo = repo_de_disco(&cwd)
        .map(|r| r.nombre)
        .or_else(|| cwd.file_name().map(|n| n.to_string_lossy().into_owned()));
    vista
}

/// Deja SIEMPRE una línea en el libro de entregas, entregue o no, y devuelve el bloque.
fn anota_entrega(
    en: &Entorno,
    h: Harness,
    ev: &Evento,
    ahora: i64,
    vista: crate::apuntes::Vista,
) -> String {
    crate::apuntes::anexa_entrega(
        en,
        &crate::apuntes::Entrega {
            ts: formatea_rfc3339_utc(ahora),
            harness: h.nombre().into(),
            session_id: ev.session_id.clone(),
            repo: vista.repo.unwrap_or_default(),
            candidatas: vista.candidatas,
            entregadas: vista.entregadas,
            bytes: vista.bloque.len(),
            cierres_candidatos: vista.cierres_candidatos,
            cierres_admitidos: vista.cierres_admitidos,
            razon: vista.razon,
        },
    );
    if !vista.bloque.is_empty() {
        registra(
            en,
            "apuntes-entregados",
            ev,
            &format!("entradas={} bytes={}", vista.entregadas, vista.bloque.len()),
        );
    }
    vista.bloque
}

/// Reglas duras para el contexto (solo Codex): bloque y avisos visibles.
fn reglas_inyecta(en: &Entorno, ev: &Evento, kb: Option<&Path>) -> (String, Vec<String>) {
    let Some(kb) = kb else {
        return (String::new(), vec![]);
    };
    let r = resuelve_reglas(kb, &cwd_de(ev), plazo_git(en));
    anota_inyeccion(en, ev, r)
}

fn anota_inyeccion(en: &Entorno, ev: &Evento, r: ResultadoReglas) -> (String, Vec<String>) {
    registra_skip(en, ev, &r);
    if !r.bloque.is_empty() {
        registra(
            en,
            "project-rules-emitted",
            ev,
            &format!("bytes={}", r.bloque.len()),
        );
    }
    (r.bloque, r.avisos)
}

/// Engine más viejo que `--min`: aviso + fallback; sin migración ni testigo (spec §4.7).
fn engine_obsoleto(en: &Entorno, h: Harness, ev: &Evento, min: &str) -> String {
    registra(
        en,
        "recall-fallback",
        ev,
        &format!("reason=engine-stale engine={VERSION} min={min}"),
    );
    let r = engine_stale(&cwd_de(ev));
    registra_skip(en, ev, &r);
    let mut aviso =
        format!("engine desactualizado ({VERSION} < {min}) — actualiza el binario instalado");
    if h == Harness::Codex {
        aviso.push_str("; sin reglas duras");
    }
    let mut visibles = vec![aviso];
    visibles.extend(r.avisos);
    let fr = Fragmentos {
        contrato: FALLBACK.into(),
        avisos: if h == Harness::Codex {
            visibles.clone()
        } else {
            vec![]
        },
        ..Fragmentos::default()
    };
    let (texto, _) = ensambla(h, &fr, en.seams.bloque_cap);
    salida_contexto(h, ev, &texto, &visibles)
}

/// `UserPromptSubmit`: compromiso con la KB (ambos harness) y, en Codex, la primera tras un
/// `PostCompact` inyecta reglas + reafirmación una vez.
fn user_prompt_submit(en: &Entorno, h: Harness, ev: &Evento) -> String {
    let _ = registra_evento(en, ev);
    let compromiso = match guarda(
        Guard::Compromiso.nombre(),
        ev,
        en,
        || compromiso(ev, en),
        Decision::Allow,
    ) {
        Decision::Steer(t) => t,
        _ => String::new(),
    };
    let (reglas, avisos) = ups_reglas(en, h, ev);
    let texto = [reglas, compromiso]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if texto.is_empty() {
        return render(h, &Decision::Allow, ev);
    }
    if h == Harness::Codex && texto.len() > SPILL_BYTES {
        registra(
            en,
            "context-spill-risk",
            ev,
            &format!("bytes={}", texto.len()),
        );
    }
    salida_contexto(h, ev, &texto, &avisos)
}

/// Reglas + reafirmación pendientes tras un `PostCompact` (solo Codex); vacío si no toca.
fn ups_reglas(en: &Entorno, h: Harness, ev: &Evento) -> (String, Vec<String>) {
    if !activo(Guard::ReglasInyecta, h, ev) || !marca_pendiente(en, ev) {
        return (String::new(), vec![]);
    }
    // Consumir antes de resolver: si algo tarda o falla, el siguiente UPS no repite.
    let _ = registra_marca(en, ev, "post-compact-consumed");
    let kb = kb_de(en);
    let (bloque, avisos) = guarda(
        Guard::ReglasInyecta.nombre(),
        ev,
        en,
        || reglas_inyecta(en, ev, kb.as_deref()),
        (String::new(), vec![]),
    );
    let fr = Fragmentos {
        reglas: bloque,
        reafirmacion: guarda(
            Guard::RecallCompact.nombre(),
            ev,
            en,
            || reafirmacion(&ev.session_id, en),
            String::new(),
        ),
        avisos: avisos.clone(),
        ..Fragmentos::default()
    };
    (ensambla(h, &fr, en.seams.bloque_cap).0, avisos)
}

/// Marca `red exit=N` con el `agent_id` cuando la salida trae la línea testigo de
/// `red-witness`: es lo que `red-gate.sh` busca por agente (#271). Solo Claude: el
/// Post de Codex no trae la salida.
fn anota_red(en: &Entorno, h: Harness, ev: &Evento) {
    if h != Harness::Claude {
        return;
    }
    if let Some(n) = testigo_red(&ev.crudo) {
        let _ = registra_marca(en, ev, &format!("red exit={n}"));
    }
}
