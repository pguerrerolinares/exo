//! Núcleo de la captura automática: borrador, barrendero, libro de asientos y tasa.
//! Sin entorno de proceso: la KB y los ajustes entran por `seams`.

#[path = "captura/fx.rs"]
mod fx;

use exo::captura::{self, Asiento};
use exo::config::Captura;
use fx::{Fx, ahora, entorno, git};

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
        (false, Some("sin-trabajo"))
    );
    assert!(
        !por("fallida").trabajo,
        "un Edit con ok=false no es trabajo"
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
    fx.sesion_cerrada("s1", "");
    let a = captura::barre(&fx.en, ahora());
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
    std::thread::sleep(std::time::Duration::from_millis(1200));
    // El corte es un `ts` de reloj de pared: si el reloj retrocedió (medido en WSL2, ~2 s),
    // los registros del tramo 2 nacerían antes del corte y el test no mediría nada.
    let corte = fx.libro()[0]["corte"].as_str().unwrap().to_string();
    if ahora() <= exo::obsolescencia::epoch_utc_de_iso8601(&corte).unwrap() {
        eprintln!("reloj de pared retrocedió; se omite");
        return;
    }

    fx.edita("s1", "src/b.txt", Some(true));
    std::fs::write(fx.repo.join("dos.txt"), "x").unwrap();
    git(&fx.repo, &["add", "dos.txt"]);
    git(&fx.repo, &["commit", "-q", "-m", "commit del tramo dos"]);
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
    assert_eq!(basura.captura_activa, None);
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
