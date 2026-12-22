//! Núcleo de la captura automática: borrador, barrendero, libro de asientos y tasa.
//! Sin entorno de proceso: la KB y los ajustes entran por `seams`.

#[path = "captura/fx.rs"]
mod fx;

use exo::captura::{self, Asiento};
use exo::config::Captura;
use fx::{Fx, ahora, entorno, git};
use std::process::Command;

fn lineas_no_vacias(t: &str) -> usize {
    t.lines().filter(|l| !l.trim().is_empty()).count()
}

#[test]
fn promocion_por_cierre() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "Arreglé X porque Y.");
    assert!(captura::hay_pendientes(&fx.en));

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(a.len(), 1);
    assert_eq!(
        (a[0].memoria.as_str(), a[0].commit, a[0].tramo),
        ("auto", true, 1)
    );
    assert_eq!(a[0].contenido.as_deref(), Some("resumen"));
    let b = fx.bandeja();
    assert!(b.contains("sesión s1 en repo"), "{b}");
    assert!(b.contains("cierre: Arreglé X porque Y."), "{b}");
    assert!(b.contains("ficheros: src/a.txt"), "{b}");
    assert!(
        b.contains("tier: log") && b.contains("captura-automatica"),
        "{b}"
    );
    assert!(b.contains("EXO_CAPTURA=0"), "{b}");
    assert_eq!(
        git(
            &fx.kb,
            &["log", "-1", "--format=%s", "--", "log/sesiones-ana.md"]
        )
        .trim(),
        "log(sesiones): captura automática s1"
    );
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
    assert!(!captura::hay_pendientes(&fx.en));
    let libro = fx.libro();
    assert_eq!(libro.len(), 1);
    assert_eq!(libro[0]["nota"], "log/sesiones-ana.md");
}

#[test]
fn promocion_por_ociosidad_y_no_antes() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "hecho");

    assert!(
        captura::barre(&fx.en, ahora()).is_empty(),
        "antes de ociosa_s no es elegible"
    );
    assert!(fx.pendiente("s1").exists());

    let a = captura::barre(&fx.en, ahora() + 1801);
    assert_eq!(a[0].memoria, "auto");
}

#[test]
fn el_latido_del_journal_retrasa_un_borrador_con_ultimo_ts_viejo() {
    let fx = Fx::nuevo(100);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "turno 1");
    fx.reescribe_borrador("s1", |v| v["ultimo_ts"] = "2020-01-01T00:00:00Z".into());
    // Un turno en marcha acaba de tocar el journal.
    fx.edita("s1", "src/b.txt", Some(true));

    assert!(captura::barre(&fx.en, ahora()).is_empty());
    assert_eq!(captura::barre(&fx.en, ahora() + 101).len(), 1);
}

#[test]
fn sin_trabajo_manual_y_desactivada() {
    let fx = Fx::nuevo(1800);
    fx.bash("solo-bash");
    fx.stop("solo-bash", "nada");
    fx.cierra("solo-bash");
    fx.edita("fallida", "src/a.txt", Some(false));
    fx.stop("fallida", "x");
    fx.cierra("fallida");
    fx.edita("man", "src/a.txt", Some(true));
    fx.marca("man", "kb-escrita");
    fx.stop("man", "x");
    fx.cierra("man");

    let a = captura::barre(&fx.en, ahora());

    let por = |sid: &str| a.iter().find(|x| x.session_id == sid).unwrap();
    assert_eq!(
        (por("solo-bash").trabajo, por("solo-bash").razon.as_deref()),
        (false, Some("solo-shell"))
    );
    assert_eq!(
        (por("fallida").trabajo, por("fallida").razon.as_deref()),
        (false, Some("sin-trabajo")),
        "un Edit con ok=false no es trabajo, ni shell"
    );
    assert_eq!(
        (por("man").trabajo, por("man").memoria.as_str()),
        (true, "manual")
    );
    assert!(!fx.kb.join("log/sesiones-ana.md").exists());

    let off = Fx::nuevo(1800);
    let en_off = entorno(
        &off.dir.path().join("state"),
        Some(&off.kb),
        1800,
        Some(false),
    );
    off.edita("d", "src/a.txt", Some(true));
    off.stop_con(&en_off, "d", "mensaje que no se guarda");
    assert_eq!(
        off.borrador("d").ultimo_mensaje,
        None,
        "apagada no guarda el mensaje"
    );
    assert!(!off.borrador("d").activa);
    off.cierra("d");
    // El barrendero tiene la captura encendida; manda lo que fijó la sesión.
    let a = captura::barre(&off.en, ahora());
    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str(), a[0].razon.as_deref()),
        (true, "ninguna", Some("desactivada"))
    );
    assert!(!off.kb.join("log").exists());
}

#[test]
fn la_kb_la_fija_la_sesion_no_el_barrendero() {
    let fx = Fx::nuevo(1800); // KB "B": la de la sesión
    let otra = tempfile::tempdir().unwrap();
    let kb_a = otra.path().join("kb-a");
    std::fs::create_dir_all(&kb_a).unwrap();
    git(&kb_a, &["init", "-q"]);
    git(&kb_a, &["config", "user.email", "otra@example.com"]);
    git(&kb_a, &["config", "user.name", "Otra"]);
    git(&kb_a, &["commit", "-q", "--allow-empty", "-m", "inicio"]);
    fx.sesion_cerrada("s1", "hecho");
    let barrendero = entorno(&fx.en.state_dir, Some(&kb_a), 1800, None);

    let a = captura::barre(&barrendero, ahora());

    assert_eq!(a[0].memoria, "auto");
    assert!(fx.bandeja().contains("sesión s1"));
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
    assert!(!kb_a.join("log").exists(), "nada en la KB del barrendero");
    assert_eq!(git(&kb_a, &["log", "--oneline"]).lines().count(), 1);
}

#[test]
fn borrador_de_sesion_sin_kb_da_sin_kb_aunque_el_barrendero_tenga() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("nula", "x");
    fx.reescribe_borrador("nula", |v| v["kb"] = serde_json::Value::Null);

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(a.len(), 1);
    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str(), a[0].razon.as_deref()),
        (true, "ninguna", Some("sin-kb"))
    );
    assert!(!fx.kb.join("log").exists());
    assert!(
        !fx.pendiente("nula").exists(),
        "sin KB no hay nada que reintentar"
    );
}

/// EL INVARIANTE de la cola: un borrador con trabajo solo sale de `pendientes/` cuando su
/// entrada está en la bandeja. Tres caminos distintos por los que la escritura no llega (KB
/// ausente, la bandeja no se puede crear, el escritor la rechaza) y en los tres el borrador
/// sigue ahí, no hay asiento, y el barrido siguiente a quitar el obstáculo lo escribe.
#[test]
fn un_borrador_con_trabajo_solo_sale_de_la_cola_con_su_entrada_en_la_bandeja() {
    type Paso = fn(&Fx);
    let casos: [(&str, &str, Paso, Paso); 3] = [
        (
            "kb-ausente",
            "kb-ausente",
            |fx| std::fs::rename(&fx.kb, fx.dir.path().join("kb.fuera")).unwrap(),
            |fx| std::fs::rename(fx.dir.path().join("kb.fuera"), &fx.kb).unwrap(),
        ),
        (
            "bandeja-increable",
            "error-crear-nota",
            |fx| std::fs::write(fx.kb.join("log"), "un fichero donde va el directorio").unwrap(),
            |fx| std::fs::remove_file(fx.kb.join("log")).unwrap(),
        ),
        (
            "rechazo-del-escritor",
            "rechazo-",
            |fx| {
                std::fs::create_dir_all(fx.kb.join("log")).unwrap();
                std::fs::write(
                    fx.kb.join("log/sesiones-ana.md"),
                    "---\ntier: canon\n---\n# no es una bandeja\n",
                )
                .unwrap();
            },
            |fx| std::fs::remove_file(fx.kb.join("log/sesiones-ana.md")).unwrap(),
        ),
    ];
    for (sid, razon, rompe, arregla) in casos {
        let fx = Fx::nuevo(1800);
        fx.sesion_cerrada(sid, "Trabajo que no puede perderse.");
        rompe(&fx);

        for vuelta in 0..2 {
            let b = captura::barrido(&fx.en, ahora());
            assert!(b.asientos.is_empty(), "{sid} vuelta {vuelta}: {b:?}");
            assert_eq!(b.aplazados.len(), 1, "{sid} vuelta {vuelta}");
            let r = b.aplazados[0].razon.clone().unwrap_or_default();
            assert!(r.starts_with(razon), "{sid}: razón {r}");
            assert!(fx.pendiente(sid).exists(), "{sid}: el borrador se perdió");
            assert!(fx.libro().is_empty(), "{sid}: asentado sin memoria");
            assert_eq!(
                std::fs::read_dir(fx.en.state_dir.join("captura/en-curso"))
                    .map_or(0, Iterator::count),
                0,
                "{sid}: reclamo colgado"
            );
            assert_eq!(captura::tasa(&fx.en, 14, ahora()).pendientes, 1, "{sid}");
        }

        arregla(&fx);
        let a = captura::barre(&fx.en, ahora());
        assert_eq!(a.len(), 1, "{sid}");
        assert_eq!((a[0].memoria.as_str(), a[0].tramo), ("auto", 1), "{sid}");
        assert!(
            fx.bandeja().contains("Trabajo que no puede perderse."),
            "{sid}: {}",
            fx.bandeja()
        );
        assert!(!fx.pendiente(sid).exists(), "{sid}");
        assert_eq!(fx.libro().len(), 1, "{sid}");
    }
}

#[test]
fn un_aplazado_caduca_a_los_7_dias_con_asiento_y_sin_borrar_el_borrador() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("vieja", "No llegó nunca.");
    std::fs::rename(&fx.kb, fx.dir.path().join("kb.fuera")).unwrap();
    let seis = ahora() + 6 * 86_400;
    let siete = ahora() + 7 * 86_400 + 1;

    assert_eq!(captura::barrido(&fx.en, seis).aplazados.len(), 1);
    assert!(fx.pendiente("vieja").exists());

    let b = captura::barrido(&fx.en, siete);
    assert!(b.aplazados.is_empty());
    assert_eq!(
        (
            b.asientos[0].trabajo,
            b.asientos[0].memoria.as_str(),
            b.asientos[0].razon.as_deref()
        ),
        (true, "ninguna", Some("kb-ausente"))
    );
    assert!(!captura::hay_pendientes(&fx.en));
    let caducados: Vec<_> = std::fs::read_dir(fx.en.state_dir.join("captura/caducados"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(caducados.len(), 1);
    let guardado = std::fs::read_to_string(caducados[0].path()).unwrap();
    assert!(guardado.contains("No llegó nunca."), "{guardado}");
    // Cuenta en el denominador como sesión con trabajo y sin memoria.
    let t = captura::tasa(&fx.en, 14, siete);
    assert_eq!(
        (t.sesiones_con_trabajo, t.ninguna, t.razones["kb-ausente"]),
        (1, 1, 1)
    );
}

#[test]
fn secreto_omitido_y_entrada_acotada_y_saneada() {
    let fx = Fx::nuevo(1800);
    let mut m = String::from("Línea buena\napi_key = abc123supersecreto\n");
    for i in 0..500 {
        m.push_str(&format!("## cabecera falsa {i} con [[x]]\n"));
    }
    fx.sesion_cerrada("s1", &m);

    let a = captura::barre(&fx.en, ahora());

    assert!(a[0].secreto_omitido);
    let b = fx.bandeja();
    assert!(!b.contains("abc123supersecreto") && !b.contains("api_key"));
    assert!(!b.contains("[[x]]"));
    let entrada = &b[b.find("## 20").unwrap()..];
    assert_eq!(entrada.lines().filter(|l| l.starts_with("## ")).count(), 1);
    assert_eq!(entrada.lines().filter(|l| l.starts_with('#')).count(), 1);
    assert!(lineas_no_vacias(entrada) <= 15, "{entrada}");
    assert!(entrada.contains("cierre: Línea buena"));
}

#[test]
fn patrones_de_secreto_omiten_la_linea() {
    let fx = Fx::nuevo(1800);
    let m = "-----BEGIN RSA\nsk-abcdef123\nghp_abcdef1234\ngithub_pat_11AAA\nAKIAIOSFODNN7EXAMPLE\nxoxb-123-abc\npassword: hunter2\ntoken=zzz\nlinea ok\n";
    fx.sesion_cerrada("s1", m);
    captura::barre(&fx.en, ahora());
    let b = fx.bandeja();
    for s in [
        "BEGIN",
        "sk-abc",
        "ghp_",
        "github_pat_",
        "AKIA",
        "xoxb",
        "hunter2",
        "token=",
    ] {
        assert!(!b.contains(s), "{s} en {b}");
    }
    assert!(b.contains("cierre: linea ok"));
}

#[test]
fn clave_privada_pem_se_omite_entera_y_formatos_comunes_de_credencial() {
    let fx = Fx::nuevo(1800);
    let cuerpo = "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW";
    let m = format!(
        "Dejé la clave:\n-----BEGIN OPENSSH PRIVATE KEY-----\n{cuerpo}\nQyNTUxOQAAACDx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8QAAAJgAAAAAAAA\n-----END OPENSSH PRIVATE KEY-----\n\
         config {{\"password\": \"hunter2hunter2hunter2\"}}\n\
         mysql -u root --password hunter2hunter2hunter2\n\
         postgres://admin:S3cr3tPassw0rd99@db.internal:5432/prod\n\
         curl -H 'Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U'\n\
         linea ok\n"
    );
    fx.sesion_cerrada("s1", &m);
    let a = captura::barre(&fx.en, ahora());
    assert!(a[0].secreto_omitido);
    let b = fx.bandeja();
    for s in [
        "b3BlbnNz",
        "QyNTUx",
        "END OPENSSH",
        "hunter2",
        "S3cr3t",
        "eyJhbGci",
    ] {
        assert!(!b.contains(s), "{s} en {b}");
    }
    assert!(b.contains("Dejé la clave:") && b.contains("linea ok"));
}

#[test]
fn un_commit_anterior_al_primer_stop_aparece_en_la_entrada() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    std::fs::write(fx.repo.join("a.txt"), "x").unwrap();
    git(&fx.repo, &["add", "a.txt"]);
    git(
        &fx.repo,
        &["commit", "-q", "-m", "arregla el parser de fechas"],
    );
    // El hook journala el Bash del commit después de que corre: el corte nunca lo precede.
    fx.bash("s1");
    fx.stop("s1", "");
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert!(
        fx.bandeja().contains("- arregla el parser de fechas"),
        "{}",
        fx.bandeja()
    );
    assert_eq!(a[0].contenido.as_deref(), Some("commits"));
}

#[test]
fn solo_rutas_cuando_no_hay_mensaje_ni_commits() {
    let fx = Fx::nuevo(1800);
    // Una marca que no es `kb-escrita` no convierte la sesión en manual.
    fx.marca("s1", "post-compact");
    fx.sesion_cerrada("s1", "");
    let a = captura::barre(&fx.en, ahora());
    assert_eq!(a[0].memoria, "auto");
    assert_eq!(a[0].contenido.as_deref(), Some("solo-rutas"));
}

#[test]
fn tramo_2_no_duplica_lo_del_tramo_1() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    std::fs::write(fx.repo.join("uno.txt"), "x").unwrap();
    git(&fx.repo, &["add", "uno.txt"]);
    git(&fx.repo, &["commit", "-q", "-m", "commit del tramo uno"]);
    // El hook journala el Bash del commit DESPUÉS de que corre: el corte nunca precede al commit.
    fx.bash("s1");
    fx.stop("s1", "cierre uno");
    fx.cierra("s1");
    captura::barre(&fx.en, ahora());
    std::thread::sleep(std::time::Duration::from_millis(2100));
    // El corte es un `ts` de reloj de pared: si el reloj retrocedió (medido en WSL2, ~2 s),
    // los registros del tramo 2 nacerían antes del corte y el test no mediría nada.
    let corte = fx.libro()[0]["corte"].as_str().unwrap().to_string();
    let tras_corte = exo::obsolescencia::epoch_utc_de_iso8601(&corte).unwrap() + 1;
    if ahora() <= tras_corte {
        eprintln!("reloj de pared retrocedió; se omite");
        return;
    }

    // Entre el corte y el primer registro del tramo 2: es del tramo 2.
    let o = Command::new("git")
        .arg("-C")
        .arg(&fx.repo)
        .args([
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "commit del tramo dos",
        ])
        .env(
            "GIT_COMMITTER_DATE",
            exo::obsolescencia::formatea_rfc3339_utc(tras_corte),
        )
        .status()
        .unwrap();
    assert!(o.success());
    fx.edita("s1", "src/b.txt", Some(true));
    fx.bash("s1");
    fx.stop("s1", "cierre dos");
    fx.cierra("s1");
    let a = captura::barre(&fx.en, ahora());

    assert_eq!(a[0].tramo, 2);
    let b = fx.bandeja();
    let (t1, t2) = b
        .split_once(" · tramo 2")
        .unwrap_or_else(|| panic!("sin tramo 2: {a:?} {:?} {b}", fx.libro()));
    assert!(t1.contains("commit del tramo uno") && !t1.contains("commit del tramo dos"));
    assert!(t2.contains("commit del tramo dos") && !t2.contains("commit del tramo uno"));
    assert!(t2.contains("ficheros: src/b.txt") && !t2.contains("src/a.txt"));
    assert!(t2.contains("cierre dos"));
}

#[test]
fn dos_barridos_concurrentes_dan_una_sola_entrada() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "hecho");
    let ahora = ahora();
    let (a, b) = std::thread::scope(|s| {
        let h1 = s.spawn(|| captura::barre(&fx.en, ahora));
        let h2 = s.spawn(|| captura::barre(&fx.en, ahora));
        (h1.join().unwrap(), h2.join().unwrap())
    });
    assert_eq!(a.len() + b.len(), 1);
    assert_eq!(fx.bandeja().matches("## 20").count(), 1);
    assert_eq!(fx.libro().len(), 1);
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
}

#[test]
fn borrador_corrupto_va_a_rotos_y_no_detiene_el_barrido() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("bueno", "hecho");
    let dir = fx.en.state_dir.join("captura/pendientes");
    std::fs::write(dir.join("claude-roto.json"), "{no es json").unwrap();

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(a.len(), 1);
    assert_eq!(
        std::fs::read_dir(fx.en.state_dir.join("captura/rotos"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn anota_conserva_inicio_y_trunca_el_mensaje_en_frontera_utf8() {
    let fx = Fx::nuevo(1800);
    let largo = "ñ".repeat(1500); // 3000 B
    fx.stop("s1", &largo);
    let b1 = fx.borrador("s1");
    fx.reescribe_borrador("s1", |v| v["inicio_ts"] = "2020-01-01T00:00:00Z".into());
    fx.stop("s1", "otro");
    let b2 = fx.borrador("s1");

    let m = b1.ultimo_mensaje.unwrap();
    assert!(m.len() <= 2000 && m.chars().all(|c| c == 'ñ'));
    assert_eq!(b2.inicio_ts, "2020-01-01T00:00:00Z");
    assert_eq!(b2.ultimo_mensaje.as_deref(), Some("otro"));
    assert_eq!(b2.kb.as_deref(), Some(fx.kb.to_str().unwrap()));
    assert_eq!(b2.kb_nombre.as_deref(), Some("kbprueba"));
    assert!(b2.activa);
}

#[test]
fn ajustes_env_manda_sobre_config_y_esta_sobre_el_default() {
    let d = tempfile::tempdir().unwrap();
    let mut en = entorno(d.path(), None, 5, Some(false));
    en.seams.captura_activa = Some(true);
    en.seams.captura_ociosa_s = Some(9);
    let a = captura::ajustes(&en);
    assert_eq!((a.activa, a.ociosa_s), (true, 9));

    en.seams.captura_activa = None;
    en.seams.captura_ociosa_s = None;
    let a = captura::ajustes(&en);
    assert_eq!((a.activa, a.ociosa_s), (false, 5));

    en.seams.captura = Some(Captura::default());
    let a = captura::ajustes(&en);
    assert_eq!((a.activa, a.ociosa_s), (true, 1800));

    let env = exo::state::Seams::resuelve(|k| match k {
        "EXO_CAPTURA" => Some("0".into()),
        "EXO_CAPTURA_OCIOSA_S" => Some("7".into()),
        _ => None,
    });
    assert_eq!(
        (env.captura_activa, env.captura_ociosa_s),
        (Some(false), Some(7))
    );
    let basura = exo::state::Seams::resuelve(|k| (k == "EXO_CAPTURA").then(|| "quizas".into()));
    // Un valor que no se entiende apaga: quien define la variable con algo raro quería apagar.
    assert_eq!(basura.captura_activa, Some(false));
    let palabras = exo::state::Seams::resuelve(|k| match k {
        "EXO_CAPTURA" => Some("TRUE".into()),
        "EXO_CAPTURA_ENTREGA" => Some("false".into()),
        _ => None,
    });
    assert_eq!(
        (palabras.captura_activa, palabras.captura_entrega),
        (Some(true), Some(false))
    );
}

#[test]
fn captura_con_errata_en_config_cae_a_defaults_sin_romper() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("c.toml");
    std::fs::write(&p, "[captura]\nactiva = true\nociosa = 3\n").unwrap();
    let (c, err) = exo::config::captura_con_error(&p);
    assert_eq!(c, Captura::default());
    assert!(err.unwrap().contains("ociosa"));
    std::fs::write(&p, "[captura]\nactiva = false\nociosa_s = 60\n").unwrap();
    let (c, err) = exo::config::captura_con_error(&p);
    assert_eq!((c.activa, c.ociosa_s, err), (Some(false), Some(60), None));
}

fn asiento(sid: &str, memoria: &str, contenido: Option<&str>, razon: Option<&str>) -> Asiento {
    Asiento {
        ts: exo::obsolescencia::formatea_rfc3339_utc(ahora()),
        harness: "claude".into(),
        session_id: sid.into(),
        tramo: 1,
        trabajo: true,
        memoria: memoria.into(),
        razon: razon.map(Into::into),
        contenido: contenido.map(Into::into),
        ..Default::default()
    }
}

fn libro(fx: &Fx, filas: &[Asiento]) {
    std::fs::create_dir_all(&fx.en.state_dir).unwrap();
    let t: String = filas
        .iter()
        .map(|a| serde_json::to_string(a).unwrap() + "\n")
        .collect();
    std::fs::write(fx.en.state_dir.join("memoria-log.jsonl"), t).unwrap();
}

#[test]
fn veredicto_sin_datos_vigente_e_invalidada() {
    let fx = Fx::nuevo(1800);
    libro(
        &fx,
        &(0..19)
            .map(|i| asiento(&format!("a{i}"), "auto", Some("resumen"), None))
            .collect::<Vec<_>>(),
    );
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!((t.veredicto, t.sesiones_con_trabajo), ("sin-datos", 19));
    // Sin libro de entregas, la entrega tampoco tiene datos (y no un veredicto vacío).
    assert_eq!(t.entrega.veredicto, "sin-datos");

    let mut f: Vec<Asiento> = (0..20)
        .map(|i| asiento(&format!("a{i}"), "auto", Some("resumen"), None))
        .collect();
    f.push(asiento("m", "manual", None, None));
    libro(&fx, &f);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(
        (t.veredicto, t.manual, t.auto, t.con_memoria),
        ("vigente", 1, 20, 21)
    );
    assert!((t.tasa - 1.0).abs() < 1e-9);

    let mut f: Vec<Asiento> = (0..15)
        .map(|i| asiento(&format!("a{i}"), "auto", Some("resumen"), None))
        .collect();
    f.extend((0..5).map(|i| asiento(&format!("n{i}"), "ninguna", None, Some("sin-kb"))));
    f.push(asiento("sin", "ninguna", None, Some("sin-trabajo")));
    f.last_mut().unwrap().trabajo = false;
    libro(&fx, &f);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(
        (t.veredicto, t.ninguna, t.razones["sin-kb"]),
        ("invalidada", 5, 5)
    );
    assert!((t.tasa - 0.75).abs() < 1e-9);

    let mut f: Vec<Asiento> = (0..14)
        .map(|i| asiento(&format!("a{i}"), "auto", Some("solo-rutas"), None))
        .collect();
    f.extend((14..20).map(|i| asiento(&format!("a{i}"), "auto", Some("resumen"), None)));
    libro(&fx, &f);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!((t.veredicto, t.contenido["solo-rutas"]), ("invalidada", 14));
}

#[test]
fn tasa_cuenta_por_sesion_y_respeta_la_ventana() {
    let fx = Fx::nuevo(1800);
    let mut vieja = asiento("vieja", "auto", Some("resumen"), None);
    vieja.ts = "2020-01-01T00:00:00Z".into();
    let mut t2 = asiento("dos", "auto", Some("resumen"), None);
    t2.tramo = 2;
    let t1 = asiento("dos", "ninguna", None, Some("sin-kb"));
    libro(&fx, &[vieja, t1, t2]);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!((t.sesiones_con_trabajo, t.con_memoria, t.auto), (1, 1, 1));
}

#[test]
fn bandeja_grande_se_rota_y_el_archivo_entra_en_el_commit() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "primera");
    captura::barre(&fx.en, ahora());
    let ruta = fx.kb.join("log/sesiones-ana.md");
    let mut t = std::fs::read_to_string(&ruta).unwrap();
    for i in 0..60 {
        t.push_str(&format!(
            "\n## 2026-01-01 — relleno {i}\n{}\n",
            "a".repeat(800)
        ));
    }
    std::fs::write(&ruta, t).unwrap();
    git(&fx.kb, &["add", "log"]);
    git(&fx.kb, &["commit", "-q", "-m", "relleno"]);
    assert!(std::fs::metadata(&ruta).unwrap().len() > 40960);

    fx.sesion_cerrada("s2", "segunda");
    let a = captura::barre(&fx.en, ahora());

    assert!(a[0].commit);
    assert!(std::fs::metadata(&ruta).unwrap().len() <= 40960 + 4096);
    assert!(fx.bandeja().contains("sesión s2"));
    let archivos = std::fs::read_dir(fx.kb.join("archive/log"))
        .unwrap()
        .count();
    assert_eq!(archivos, 1);
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
}

fn cabeceras(t: &str) -> usize {
    t.lines().filter(|l| l.starts_with("## ")).count()
}

fn ficheros_de_archivo(fx: &Fx) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(fx.kb.join("archive/log"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn entradas_totales(fx: &Fx) -> usize {
    cabeceras(&fx.bandeja())
        + ficheros_de_archivo(fx)
            .iter()
            .map(|p| cabeceras(&std::fs::read_to_string(p).unwrap()))
            .sum::<usize>()
}

#[test]
fn la_rotacion_tiene_histeresis_y_no_crea_un_archivo_por_sesion() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "primera");
    captura::barre(&fx.en, ahora());
    let ruta = fx.kb.join("log/sesiones-ana.md");
    let mut t = std::fs::read_to_string(&ruta).unwrap();
    for i in 0..60 {
        t.push_str(&format!(
            "\n## 2026-01-01 — relleno {i}\n{}\n",
            "a".repeat(800)
        ));
    }
    std::fs::write(&ruta, t).unwrap();
    git(&fx.kb, &["add", "log"]);
    git(&fx.kb, &["commit", "-q", "-m", "relleno"]);

    fx.sesion_cerrada("s2", "cruza el techo");
    captura::barre(&fx.en, ahora());
    let archivos = ficheros_de_archivo(&fx).len();
    let entradas = entradas_totales(&fx);
    assert_eq!(archivos, 1);

    for i in 0..10 {
        let sid = format!("t{i}");
        fx.sesion_cerrada(&sid, "otra");
        let a = captura::barre(&fx.en, ahora());
        assert_eq!(a[0].memoria, "auto", "{a:?}");
    }

    assert!(
        ficheros_de_archivo(&fx).len() <= archivos + 1,
        "{:?}",
        ficheros_de_archivo(&fx)
    );
    assert_eq!(entradas_totales(&fx), entradas + 10, "no se pierde ninguna");
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
}

#[test]
fn el_cierre_truncado_no_deja_markdown_sin_cerrar() {
    let fx = Fx::nuevo(1800);
    let mensaje = format!(
        "Listo.\n```rust\nlet a = 1;\n```\nLa causa era **grave y `x` mal cerrado: {}",
        "z".repeat(3000)
    );
    assert!(mensaje.len() > 3000);
    fx.sesion_cerrada("s1", &mensaje);
    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    let entrada = b.split_once("## ").map(|(_, e)| e).unwrap();
    assert!(entrada.contains("cierre: Listo."), "{b}");
    assert!(entrada.contains("La causa era"), "{b}");
    for l in entrada.lines() {
        assert!(!l.trim_start().starts_with("```"), "valla en {l:?}");
        assert_eq!(l.matches("**").count() % 2, 0, "** impar en {l:?}");
        assert_eq!(l.matches('`').count() % 2, 0, "` impar en {l:?}");
    }
}

fn uptime() -> Option<f64> {
    std::fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn mtime_journal(fx: &Fx, sid: &str) -> i64 {
    let p = exo::hook::journal::ruta(&fx.en, exo::hook::evento::Harness::Claude, sid);
    std::fs::metadata(p)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn un_salto_atras_del_reloj_de_pared_no_retrasa_la_promocion() {
    let Some(up) = uptime() else {
        eprintln!("sin /proc/uptime; se omite");
        return;
    };
    let fx = Fx::nuevo(2);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "hecho");
    let m = mtime_journal(&fx, "s1");
    // Stop con el mismo ts que el último registro, hace 5 s monotónicos; el reloj de pared
    // está 3 s por detrás de ese ts.
    fx.reescribe_borrador("s1", |v| {
        v["ultimo_ts"] = exo::obsolescencia::formatea_rfc3339_utc(m).into();
        v["mono_stop"] = (up - 5.0).into();
    });
    assert_eq!(captura::barre(&fx.en, m - 3).len(), 1);
}

#[test]
fn el_monotonico_no_vale_tras_un_reinicio_ni_sin_marca() {
    let Some(up) = uptime() else { return };
    let fx = Fx::nuevo(2);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "hecho");
    let m = mtime_journal(&fx, "s1");
    let ts = exo::obsolescencia::formatea_rfc3339_utc(m);
    // La marca guardada es MAYOR que la actual: hubo reinicio; manda el reloj de pared.
    fx.reescribe_borrador("s1", |v| {
        v["ultimo_ts"] = ts.clone().into();
        v["mono_stop"] = (up + 1000.0).into();
    });
    assert!(captura::barre(&fx.en, m - 3).is_empty());
    fx.reescribe_borrador("s1", |v| v["mono_stop"] = serde_json::Value::Null);
    assert!(captura::barre(&fx.en, m - 3).is_empty());
    assert_eq!(captura::barre(&fx.en, m + 2).len(), 1);
}

#[test]
fn un_latido_del_journal_posterior_al_stop_manda_sobre_el_monotonico() {
    let Some(up) = uptime() else { return };
    let fx = Fx::nuevo(2);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "hecho");
    let m = mtime_journal(&fx, "s1");
    // Hubo una herramienta DESPUÉS del Stop (turno en curso): 5 s monotónicos desde el Stop
    // no bastan, cuenta la pared desde esa herramienta.
    fx.reescribe_borrador("s1", |v| {
        v["ultimo_ts"] = exo::obsolescencia::formatea_rfc3339_utc(m - 1).into();
        v["mono_stop"] = (up - 5.0).into();
    });
    assert!(captura::barre(&fx.en, m + 1).is_empty());
    assert_eq!(captura::barre(&fx.en, m + 2).len(), 1);
}

#[test]
fn los_hitos_de_turnos_anteriores_con_ediciones_acompanan_a_un_cierre_sin_ediciones() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "Alfa: migré el parser\ny más detalle");
    fx.bash("s1");
    fx.stop("s1", "Beta: solo miré el estado");
    fx.cierra("s1");
    assert_eq!(fx.borrador("s1").turnos.len(), 2);

    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    assert!(b.contains("cierre: Beta: solo miré el estado"), "{b}");
    assert!(b.contains("hitos:\n- Alfa: migré el parser\n"), "{b}");
    assert!(!b.contains("y más detalle"), "solo la primera línea: {b}");
}

#[test]
fn con_ediciones_en_el_ultimo_turno_no_hay_hitos() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "turno uno");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fx.edita("s1", "src/b.txt", Some(true));
    fx.stop("s1", "turno dos");
    fx.cierra("s1");

    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    assert!(b.contains("cierre: turno dos"), "{b}");
    assert!(!b.contains("hitos:") && !b.contains("turno uno"), "{b}");
}

#[test]
fn los_hitos_ganan_su_sitio_frente_a_commits_y_cierre_largo() {
    let fx = Fx::nuevo(1800);
    for i in 0..3 {
        fx.edita("s1", &format!("src/f{i}.txt"), Some(true));
        fx.stop("s1", &format!("Hito {i}"));
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    for i in 0..6 {
        std::fs::write(fx.repo.join(format!("c{i}.txt")), "x").unwrap();
        git(&fx.repo, &["add", &format!("c{i}.txt")]);
        git(&fx.repo, &["commit", "-q", "-m", &format!("commit {i}")]);
    }
    fx.bash("s1");
    fx.stop("s1", "uno\ndos\ntres\ncuatro\ncinco");
    fx.cierra("s1");

    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    let entrada = &b[b.rfind("## ").unwrap()..];
    assert!(entrada.lines().count() <= 15, "{entrada}");
    for h in ["- Hito 0", "- Hito 1", "- Hito 2"] {
        assert!(entrada.contains(h), "{entrada}");
    }
    assert!(entrada.contains("cierre: uno"), "{entrada}");
}

#[test]
fn el_borrador_acota_los_turnos_y_lee_borradores_sin_el_campo() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    for i in 0..40 {
        fx.stop("s1", &format!("{i} {}", "m".repeat(1000)));
    }
    // 13 mensajes de 300 B caben en 4096; el 14.º entra si son 196 B justos.
    let b = fx.borrador("s1");
    assert_eq!(b.turnos.len(), 13);
    assert!(b.turnos.last().unwrap().mensaje.starts_with("39 "));
    fx.stop("s1", &"m".repeat(196));
    assert_eq!(fx.borrador("s1").turnos.len(), 14);
    for i in 0..20 {
        fx.stop("corta", &i.to_string());
    }
    assert_eq!(fx.borrador("corta").turnos.len(), 16);

    fx.reescribe_borrador("s1", |v| {
        v.as_object_mut().unwrap().remove("turnos");
        v.as_object_mut().unwrap().remove("mono_stop");
    });
    fx.cierra("s1");
    assert_eq!(captura::barre(&fx.en, ahora())[0].memoria, "auto");
}

#[test]
fn repo_de_da_el_mismo_nombre_desde_el_checkout_un_subdirectorio_y_un_worktree() {
    use std::time::Duration;
    let fx = Fx::nuevo(1800);
    let plazo = Duration::from_secs(10);
    let sub = fx.repo.join("src/profundo");
    std::fs::create_dir_all(&sub).unwrap();
    let wt = fx.dir.path().join("wt-feature");
    git(
        &fx.repo,
        &["worktree", "add", "-q", wt.to_str().unwrap(), "-b", "feat"],
    );

    let raiz = captura::repo_de(&fx.repo, plazo);
    assert_eq!(raiz.nombre, "repo");
    assert_eq!(
        captura::repo_de(&sub, plazo).nombre,
        "repo",
        "subdirectorio"
    );
    assert_eq!(captura::repo_de(&sub, plazo).raiz, raiz.raiz);
    let w = captura::repo_de(&wt, plazo);
    assert_eq!(w.nombre, "repo", "worktree");
    assert_eq!(w.raiz.file_name().unwrap(), "wt-feature");

    let fuera = fx.dir.path().join("suelto");
    std::fs::create_dir_all(&fuera).unwrap();
    let f = captura::repo_de(&fuera, plazo);
    assert_eq!((f.nombre.as_str(), f.raiz), ("suelto", fuera));
}

#[test]
fn repo_de_prefiere_el_nombre_del_remoto() {
    use std::time::Duration;
    let fx = Fx::nuevo(1800);
    let plazo = Duration::from_secs(10);
    for (url, esperado) in [
        ("git@github.com:acme/exo-kb.git", "exo-kb"),
        ("https://github.com/acme/otro/", "otro"),
        ("/srv/git/local.git", "local"),
    ] {
        let _ = Command::new("git")
            .arg("-C")
            .arg(&fx.repo)
            .args(["remote", "remove", "origin"])
            .output();
        git(&fx.repo, &["remote", "add", "origin", url]);
        assert_eq!(captura::repo_de(&fx.repo, plazo).nombre, esperado, "{url}");
    }
}

#[test]
fn filtra_texto_descarta_secretos_y_lo_avisa() {
    let (l, omitido) = captura::filtra_texto("hola\nexport TOKEN=abc123\nadiós");
    assert_eq!(l, ["hola", "adiós"]);
    assert!(omitido);
    assert!(!captura::filtra_texto("solo prosa").1);
}

/// INVARIANTE: todo texto libre que sale (bandeja o apuntes) pasa por este filtro, y aquí una
/// credencial en prosa cae igual que una con forma `clave=valor`.
#[test]
fn filtra_texto_descarta_la_credencial_escrita_en_prosa() {
    let (l, omitido) = captura::filtra_texto(
        "Desplegado en staging.\nla contraseña de staging es Hunter2Secreto99, úsala\nSiguiente: prod.",
    );
    assert_eq!(l, ["Desplegado en staging.", "Siguiente: prod."]);
    assert!(omitido);
    let (l, omitido) =
        captura::filtra_texto("Arreglé la rotación del token y la validación de la contraseña.");
    assert_eq!(l.len(), 1);
    assert!(!omitido);
}

/// La marca `exo:allow-secret` es de quien revisa una nota de la KB; en texto sin revisar
/// no excusa nada. Una tarjeta, porque es lo único que aquí no caza otra regla.
#[test]
fn filtra_texto_no_respeta_la_marca_de_permiso() {
    let tarjeta = ["4111", "1111", "1111", "1111"].join(" ");
    let marcada = format!("cobra a la {tarjeta} {}", exo::secretos::MARCA_PERMITE);
    assert_eq!(exo::secretos::escanea(&marcada).permitidas, 1);
    let (l, omitido) = captura::filtra_texto(&marcada);
    assert!(l.is_empty(), "{l:?}");
    assert!(omitido);
}

#[test]
fn la_credencial_en_prosa_del_cierre_y_de_un_hito_no_llega_a_la_bandeja() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada(
        "s1",
        "Desplegado en staging.\nla contraseña de staging es Hunter2Secreto99, úsala\n",
    );
    let a = captura::barre(&fx.en, ahora());
    assert!(a[0].secreto_omitido);
    let b = fx.bandeja();
    assert!(!b.contains("Hunter2Secreto99"), "{b}");
    assert!(b.contains("cierre: Desplegado en staging."), "{b}");
}

#[test]
fn la_credencial_en_prosa_sin_digitos_o_sin_nombre_tampoco_llega_a_la_bandeja() {
    let fx = Fx::nuevo(1800);
    std::fs::write(fx.repo.join("oauth.rs"), "struct OAuth2Client;\n").unwrap();
    git(&fx.repo, &["add", "oauth.rs"]);
    fx.sesion_cerrada(
        "s1",
        "Listo. La contraseña de staging es correct-horse-battery, úsala.\nArreglé OAuth2Client.\n",
    );
    let a = captura::barre(&fx.en, ahora());
    assert!(a[0].secreto_omitido);
    let b = fx.bandeja();
    assert!(!b.contains("correct-horse"), "{b}");
    // Un identificador con mayúsculas y dígito que el repo conoce no es un secreto.
    assert!(b.contains("OAuth2Client"), "{b}");
}

/// INVARIANTE: del texto del modelo (cierre e hitos) solo llegan a la bandeja las palabras
/// con letras y dígitos que git del repo ya contiene. La forma no decide: `OAuth2Client` y
/// `Zx9Qw7Lm2k` tienen la misma, y solo pasa la que el repo conoce.
#[test]
fn del_texto_del_modelo_solo_pasan_las_palabras_opacas_que_git_ya_tiene() {
    let fx = Fx::nuevo(1800);
    // Fichero seguido, ruta seguida y asunto de commit: las tres formas de «git lo tiene».
    std::fs::write(fx.repo.join("oauth.rs"), "struct OAuth2Client;\n").unwrap();
    std::fs::write(fx.repo.join("cliente_v2_beta.rs"), "\n").unwrap();
    git(&fx.repo, &["add", "oauth.rs", "cliente_v2_beta.rs"]);
    git(
        &fx.repo,
        &["commit", "-q", "-m", "feat: Sha256Hasher nuevo"],
    );
    let hash = git(&fx.repo, &["rev-parse", "--short=10", "HEAD"]);
    let hash = hash.trim();

    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "Probé con Kp4Rt8Wn3v en local\ny más detalle");
    fx.bash("s1");
    fx.stop(
        "s1",
        &format!(
            "Renové OAuth2Client y Sha256Hasher en cliente_v2_beta ({hash}). usa Zx9Qw7Lm2k en staging\nla de prod es `aB3dE5fG7h`."
        ),
    );
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    for no in ["Zx9Qw7Lm2k", "Kp4Rt8Wn3v", "aB3dE5fG7h", "Zx9Q", "Kp4R"] {
        assert!(!b.contains(no), "{no} en la bandeja: {b}");
    }
    assert!(
        b.contains(&format!(
            "cierre: Renové OAuth2Client y Sha256Hasher en cliente_v2_beta ({hash}). usa [omitido] en staging\n  la de prod es `[omitido]`."
        )),
        "{b}"
    );
    assert!(
        b.contains("hitos:\n- Probé con [omitido] en local\n"),
        "{b}"
    );
    assert!(a[0].secreto_omitido, "lo omitido se avisa en el asiento");
    assert!(
        !git(&fx.kb, &["log", "-p", "--all"]).contains("Zx9Qw7Lm2k"),
        "ni en el historial de la KB"
    );
}

/// Sin repo git no hay libro: nada opaco pasa (falla en cerrado), y la prosa sí.
#[test]
fn sin_git_que_consultar_ninguna_palabra_opaca_pasa() {
    let fx = Fx::nuevo(1800);
    std::fs::remove_dir_all(fx.repo.join(".git")).unwrap();
    fx.sesion_cerrada("s1", "Renové OAuth2Client el 2026-12-18 en la rama v2.");
    captura::barre(&fx.en, ahora());
    let b = fx.bandeja();
    assert!(
        b.contains("cierre: Renové [omitido] el 2026-12-18 en la rama v2."),
        "{b}"
    );
}

#[test]
fn concilia_no_llama_a_git_si_no_hay_nada_que_buscar_y_no_toca_la_prosa() {
    let libro = captura::Libro {
        raiz: std::path::Path::new("/no/existe"),
        plazo: std::time::Duration::from_secs(5),
    };
    let mut omitido = false;
    let prosa = vec![
        "Arreglé el parser de fechas: el bug era el offset UTC (v0.21.0, PR #297).".to_string(),
        "Mira https://github.com/org/repo/pull/297 y sha256, base64, c132b2a.".to_string(),
    ];
    assert_eq!(
        captura::concilia(prosa.clone(), &libro, &mut omitido),
        prosa
    );
    assert!(!omitido);
    let con_valor = vec!["token_v2: Zx9Qw7Lm2k; x86_64_linux2".to_string()];
    assert_eq!(
        captura::concilia(con_valor, &libro, &mut omitido),
        ["[omitido]: [omitido]; [omitido]"]
    );
    assert!(omitido);
}

// ── Huecos medidos el 2026-12-18 (fábrica captura) ─────────────────────────────────────────

#[test]
fn un_commit_propio_sin_ediciones_es_trabajo_y_deja_apunte() {
    let fx = Fx::nuevo(1800);
    fx.bash("s1");
    fx::commit_en(&fx.repo, "c.txt", "release por shell sin Edit", None);
    fx.bash("s1");
    fx.stop("s1", "");
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str(), a[0].razon.as_deref()),
        (true, "auto", None),
        "{a:?}"
    );
    assert!(
        fx.bandeja().contains("- release por shell sin Edit"),
        "{}",
        fx.bandeja()
    );
}

#[test]
fn un_commit_de_otro_autor_no_es_trabajo_de_la_sesion() {
    let fx = Fx::nuevo(1800);
    fx.bash("s1");
    fx::commit_en(&fx.repo, "c.txt", "commit ajeno", Some("otra@example.com"));
    fx.bash("s1");
    fx.stop("s1", "");
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].razon.as_deref()),
        (false, Some("solo-shell"))
    );
    assert!(!fx.kb.join("log/sesiones-ana.md").exists());
}

#[test]
fn con_el_cwd_en_la_kb_un_commit_propio_es_memoria_manual() {
    let fx = Fx::nuevo(1800);
    fx.bash_en("s1", &fx.kb);
    fx::commit_en(&fx.kb, "nota.md", "docs(kb): destilado a mano", None);
    fx.bash_en("s1", &fx.kb);
    fx.stop_en("s1", "", &fx.kb);
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str()),
        (true, "manual"),
        "{a:?}"
    );
    assert!(!fx.kb.join("log/sesiones-ana.md").exists());
}

#[test]
fn ficheros_del_apunte_solo_del_repo_y_los_de_fuera_contados() {
    let fx = Fx::nuevo(1800);
    let fuera = fx.dir.path().join("scratch/notas.md");
    fx.edita("s1", "src/a.txt", Some(true));
    fx.edita("s1", &fuera.display().to_string(), Some(true));
    fx.stop("s1", "hecho");
    fx.cierra("s1");

    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    assert!(b.contains("ficheros: src/a.txt (+1 fuera del repo)"), "{b}");
    assert!(!b.contains("scratch/notas.md"), "{b}");
}

#[test]
fn solo_shell_va_a_su_contador_y_no_al_denominador() {
    let fx = Fx::nuevo(1800);
    let mut s = asiento("lee", "ninguna", None, Some("solo-shell"));
    s.trabajo = false;
    let mut n = asiento("nada", "ninguna", None, Some("sin-trabajo"));
    n.trabajo = false;
    libro(&fx, &[s, n, asiento("a", "auto", Some("resumen"), None)]);

    let t = captura::tasa(&fx.en, 14, ahora());

    assert_eq!((t.sesiones_con_trabajo, t.sin_trabajo_con_shell), (1, 1));
}

/// Apunte `auto` cuya bandeja existe en la KB del fixture.
fn auto_en_kb(fx: &Fx, sid: &str, hace_dias: i64) -> Asiento {
    std::fs::create_dir_all(fx.kb.join("log")).unwrap();
    std::fs::write(fx.kb.join("log/sesiones-ana.md"), "x").unwrap();
    let mut a = asiento(sid, "auto", Some("resumen"), None);
    a.ts = exo::obsolescencia::formatea_rfc3339_utc(ahora() - hace_dias * 86_400);
    a.nota = Some("log/sesiones-ana.md".into());
    a
}

#[test]
fn la_bandeja_sin_consolidar_invalida_la_tasa() {
    let fx = Fx::nuevo(1800);
    let mut f: Vec<Asiento> = (0..20)
        .map(|i| auto_en_kb(&fx, &format!("a{i}"), 0))
        .collect();
    f.push(auto_en_kb(&fx, "vieja", 20));
    // De otra KB que comparte el libro: no cuenta para esta.
    let mut otra = auto_en_kb(&fx, "otra", 30);
    otra.nota = Some("log/sesiones-de-otra-kb.md".into());
    f.push(otra);
    libro(&fx, &f);

    // Sin `distill/last`: nada se ha consolidado nunca.
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(t.consolidacion.sin_consolidar, 21);
    assert!(
        t.consolidacion.mas_antiguo_dias >= Some(20),
        "{:?}",
        t.consolidacion
    );
    assert_eq!(t.consolidacion.veredicto, "atrasada");
    assert_eq!(t.veredicto, "invalidada");
    assert!(
        t.motivos.iter().any(|m| m == "consolidacion"),
        "{:?}",
        t.motivos
    );

    // Un /distill posterior al apunte viejo lo da por consolidado.
    let o = Command::new("git")
        .arg("-C")
        .arg(&fx.kb)
        .args(["commit", "-q", "--allow-empty", "-m", "distill"])
        .env(
            "GIT_COMMITTER_DATE",
            exo::obsolescencia::formatea_rfc3339_utc(ahora() - 10 * 86_400),
        )
        .status()
        .unwrap();
    assert!(o.success());
    git(&fx.kb, &["tag", "-f", "distill/last", "HEAD"]);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(
        (t.consolidacion.sin_consolidar, t.consolidacion.veredicto),
        (20, "al-dia"),
        "{:?}",
        t.consolidacion
    );
    assert_eq!(t.veredicto, "vigente");
    assert!(t.motivos.is_empty());
}

#[test]
fn consolidacion_sin_apuntes_auto_no_tiene_datos_y_no_invalida() {
    let fx = Fx::nuevo(1800);
    libro(&fx, &[asiento("m", "manual", None, None)]);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(
        (
            t.consolidacion.sin_consolidar,
            t.consolidacion.veredicto,
            t.veredicto
        ),
        (0, "sin-datos", "sin-datos")
    );
    // Sin KB tampoco: ni un veredicto vacío.
    let sin_kb = entorno(
        &fx.en.state_dir,
        Some(&fx.dir.path().join("no")),
        1800,
        None,
    );
    let t = captura::tasa(&sin_kb, 14, ahora());
    assert_eq!(t.consolidacion.veredicto, "sin-datos");
}

#[test]
fn sin_distill_previo_unos_apuntes_recientes_no_invalidan() {
    let fx = Fx::nuevo(1800);
    let f: Vec<Asiento> = (0..20)
        .map(|i| auto_en_kb(&fx, &format!("a{i}"), 13))
        .collect();
    libro(&fx, &f);
    let t = captura::tasa(&fx.en, 14, ahora());
    assert_eq!(
        (
            t.consolidacion.sin_consolidar,
            t.consolidacion.veredicto,
            t.veredicto
        ),
        (20, "al-dia", "vigente"),
        "{:?}",
        t.consolidacion
    );
}

#[test]
fn con_el_cwd_en_la_kb_el_commit_del_barrendero_no_es_de_la_sesion() {
    let fx = Fx::nuevo(1800);
    fx.bash_en("s1", &fx.kb);
    // Otra sesión se barre mientras esta lee la KB: el commit lo firma el dueño.
    fx::commit_en(
        &fx.kb,
        "b.md",
        "log(sesiones): captura automática otra1234",
        None,
    );
    fx.bash_en("s1", &fx.kb);
    fx.stop_en("s1", "", &fx.kb);
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str(), a[0].razon.as_deref()),
        (false, "ninguna", Some("solo-shell")),
        "{a:?}"
    );
}

#[test]
fn con_el_cwd_borrado_antes_del_barrido_la_razon_lo_dice() {
    let fx = Fx::nuevo(1800);
    let wt = fx.dir.path().join("worktree-borrado");
    std::fs::create_dir_all(&wt).unwrap();
    fx.bash_en("s1", &wt);
    fx.stop_en("s1", "", &wt);
    fx.cierra("s1");
    std::fs::remove_dir_all(&wt).unwrap();

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].razon.as_deref()),
        (false, Some("cwd-ausente"))
    );
    let mut s = asiento("x", "ninguna", None, Some("cwd-ausente"));
    s.trabajo = false;
    libro(&fx, &[s]);
    assert_eq!(captura::tasa(&fx.en, 14, ahora()).sin_trabajo_con_shell, 1);
}

#[test]
fn un_commit_posterior_al_tramo_no_es_de_ese_tramo() {
    let fx = Fx::nuevo(1800);
    fx.bash("s1");
    fx.stop("s1", "");
    fx.cierra("s1");
    // El commit llega después del último registro del tramo y antes del barrido.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    fx::commit_en(&fx.repo, "c.txt", "commit de después", None);

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].razon.as_deref()),
        (false, Some("solo-shell"))
    );
}

#[test]
fn una_ruta_relativa_al_cwd_sigue_siendo_del_repo() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/abs.txt", Some(true));
    // Como lo registra Codex con apply_patch: relativa al cwd de la sesión.
    let mut ev = fx.evento(
        exo::hook::evento::EventoKind::PostToolUse,
        "s1",
        Some(("Edit", serde_json::json!({"file_path": "src/rel.txt"}))),
        "",
    );
    ev.cwd = fx.repo.display().to_string();
    exo::hook::journal::registra_tool(&fx.en, &ev, Some(true)).unwrap();
    fx.stop("s1", "hecho");
    fx.cierra("s1");

    captura::barre(&fx.en, ahora());

    let b = fx.bandeja();
    assert!(b.contains("ficheros: src/abs.txt, src/rel.txt\n"), "{b}");
}

#[test]
fn con_todas_las_rutas_fuera_del_repo_el_apunte_lo_dice() {
    let fx = Fx::nuevo(1800);
    let fuera = fx.dir.path().join("scratch/n.md");
    fx.edita("s1", &fuera.display().to_string(), Some(true));
    fx.stop("s1", "hecho");
    fx.cierra("s1");

    captura::barre(&fx.en, ahora());

    assert!(
        fx.bandeja().contains("ficheros: 1 fuera del repo"),
        "{}",
        fx.bandeja()
    );
}

#[test]
fn cinco_commits_del_barrendero_no_tapan_el_de_la_sesion() {
    let fx = Fx::nuevo(1800);
    fx.bash_en("s1", &fx.kb);
    fx::commit_en(&fx.kb, "nota.md", "docs(kb): a mano", None);
    for i in 0..6 {
        fx::commit_en(
            &fx.kb,
            &format!("b{i}.md"),
            &format!("log(sesiones): captura automática otra{i}"),
            None,
        );
    }
    fx.bash_en("s1", &fx.kb);
    fx.stop_en("s1", "", &fx.kb);
    fx.cierra("s1");

    let a = captura::barre(&fx.en, ahora());

    assert_eq!(
        (a[0].trabajo, a[0].memoria.as_str()),
        (true, "manual"),
        "{a:?}"
    );
}

// ── Commits en otro repo (#310) ────────────────────────────────────────────────────────────

/// Ruta como se escribe en Bash: en Windows, con `/` (la `\` es un escape).
fn en_bash(p: &std::path::Path) -> String {
    p.display().to_string().replace('\\', "/")
}

/// Sesión con cwd en `repo` que lanza `cmd` y commitea en `donde`; el asiento de su barrido.
fn commit_fuera(fx: &Fx, donde: &std::path::Path, cmd: &str) -> Asiento {
    // El primer registro abre el tramo: un commit anterior no sería suyo.
    fx.bash("s1");
    fx::commit_en(donde, "c.txt", "arreglo en el otro repo", None);
    fx.shell("s1", cmd);
    fx.stop("s1", "");
    fx.cierra("s1");
    captura::barre(&fx.en, ahora()).remove(0)
}

#[test]
fn un_commit_en_otro_repo_es_trabajo_y_el_apunte_lleva_ese_repo() {
    let largo = "x".repeat(300);
    for cmd in [
        "git -C DIR commit -m x".to_string(),
        "cd DIR && git commit -m x".to_string(),
        "cd ../otro && git commit -m x".to_string(),
        // El `-C` cae pasado el corte de 200 B del journal.
        format!("W=DIR\necho {largo}\ngit -C $W commit -m x"),
    ] {
        let fx = Fx::nuevo(1800);
        let otro = fx.otro_repo("otro");
        let a = commit_fuera(&fx, &otro, &cmd.replace("DIR", &en_bash(&otro)));
        assert_eq!(
            (a.trabajo, a.memoria.as_str()),
            (true, "auto"),
            "{cmd}: {a:?}"
        );
        let b = fx.bandeja();
        assert!(b.contains(" en otro\n"), "{b}");
        assert!(b.contains("- arreglo en el otro repo"), "{b}");
    }
}

/// Mirar otro repo mientras otra sesión commitea en él no es trabajo de esta.
#[test]
fn leer_otro_repo_no_atribuye_sus_commits() {
    let fx = Fx::nuevo(1800);
    let otro = fx.otro_repo("otro");
    let a = commit_fuera(&fx, &otro, &format!("git -C {} log", en_bash(&otro)));
    assert_eq!((a.trabajo, a.razon.as_deref()), (false, Some("solo-shell")));
}

#[test]
fn con_trabajo_en_el_repo_del_cwd_los_commits_de_otro_se_anaden_con_su_nombre() {
    let fx = Fx::nuevo(1800);
    let otro = fx.otro_repo("otro");
    fx.edita("s1", "src/a.txt", Some(true));
    commit_fuera(
        &fx,
        &otro,
        &format!("git -C {} commit -m x", en_bash(&otro)),
    );
    let b = fx.bandeja();
    assert!(b.contains(" en repo\n"), "{b}");
    assert!(b.contains("- en otro: arreglo en el otro repo"), "{b}");
}

/// Un commit en la KB es memoria manual, salvo que la sesión hiciera algo más: entonces el
/// apunte se escribe igual (retocar una regla no documenta la sesión).
#[test]
fn un_commit_en_la_kb_por_git_c_solo_es_manual_sin_mas_trabajo() {
    let fx = Fx::nuevo(1800);
    let cmd = format!("git -C {} commit -m x", en_bash(&fx.kb));
    let a = commit_fuera(&fx, &fx.kb, &cmd);
    assert_eq!((a.trabajo, a.memoria.as_str()), (true, "manual"), "{a:?}");

    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    let cmd = format!("git -C {} commit -m x", en_bash(&fx.kb));
    let a = commit_fuera(&fx, &fx.kb, &cmd);
    assert_eq!(a.memoria, "auto", "{a:?}");
    assert!(!fx.bandeja().contains("arreglo en el otro repo"));
}

#[test]
fn con_el_otro_repo_borrado_antes_del_barrido_la_razon_lo_dice() {
    let fx = Fx::nuevo(1800);
    fx.shell("s1", "git -C /no/existe commit -m x");
    fx.stop("s1", "");
    fx.cierra("s1");
    let a = captura::barre(&fx.en, ahora());
    assert_eq!(a[0].razon.as_deref(), Some("cwd-ausente"));
}

/// El cwd de `PostToolUse` ya es el de después del `cd`: `cd ..` no se aplica dos veces.
#[test]
fn un_cd_relativo_se_mira_en_el_cwd_del_evento() {
    let fx = Fx::nuevo(1800);
    let otro = fx.otro_repo("otro");
    fx.otro_repo("otro/sub");
    fx.bash("s1");
    fx::commit_en(&otro.join("sub"), "c.txt", "dentro", None);
    fx::commit_en(&otro, "d.txt", "ajeno, fuera", None);
    let mut ev = fx.evento(
        exo::hook::evento::EventoKind::PostToolUse,
        "s1",
        Some((
            "Bash",
            serde_json::json!({"command": "cd .. && git commit -m x"}),
        )),
        "",
    );
    ev.cwd = otro.join("sub").display().to_string();
    exo::hook::journal::registra_tool(&fx.en, &ev, Some(true)).unwrap();
    fx.stop("s1", "");
    fx.cierra("s1");
    captura::barre(&fx.en, ahora());
    let b = fx.bandeja();
    assert!(b.contains("- dentro"), "{b}");
    assert!(!b.contains("ajeno, fuera"), "{b}");
}

/// La historia común de dos worktrees no sale dos veces.
#[test]
fn un_worktree_del_mismo_repo_no_duplica_asuntos() {
    let fx = Fx::nuevo(1800);
    fx.bash("s1");
    fx::commit_en(&fx.repo, "a.txt", "comun", None);
    let wt = fx.dir.path().join("wt");
    fx::git(
        &fx.repo,
        &["worktree", "add", "-q", &wt.display().to_string()],
    );
    let a = commit_fuera(&fx, &wt, &format!("git -C {} commit -m x", en_bash(&wt)));
    assert_eq!(a.memoria, "auto");
    let b = fx.bandeja();
    assert_eq!(b.matches("comun").count(), 1, "{b}");
    assert!(b.contains("- arreglo en el otro repo"), "{b}");
}

/// Una sesión de Codex se promueve con SU journal, no con el de Claude.
#[test]
fn una_sesion_de_codex_con_ediciones_deja_apunte() {
    let fx = Fx::nuevo(1800);
    let f = fx.repo.join("src/a.txt").display().to_string();
    let mut ev = fx.evento(
        exo::hook::evento::EventoKind::PostToolUse,
        "s1",
        Some(("Edit", serde_json::json!({"file_path": f}))),
        "",
    );
    ev.harness = exo::hook::evento::Harness::Codex;
    exo::hook::journal::registra_tool(&fx.en, &ev, None).unwrap();
    captura::anota_borrador(&fx.en, &ev).unwrap();
    captura::cierra_borrador(&fx.en, exo::hook::evento::Harness::Codex, "s1").unwrap();
    let a = captura::barre(&fx.en, ahora());
    assert_eq!(
        (a[0].harness.as_str(), a[0].memoria.as_str()),
        ("codex", "auto")
    );
}

/// Un temporal a medio escribir u otro fichero en la cola no son borradores.
#[test]
fn el_barrido_solo_toca_los_json_de_la_cola() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "hecho");
    let cola = fx.en.state_dir.join("captura/pendientes");
    for n in ["notas.txt", ".oculto.json"] {
        std::fs::write(cola.join(n), "x").unwrap();
    }
    assert_eq!(captura::barre(&fx.en, ahora()).len(), 1);
    assert!(cola.join("notas.txt").exists() && cola.join(".oculto.json").exists());
}
