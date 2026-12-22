//! `exo captura barre|tasa` contra el binario real: procesos concurrentes, `index.lock` ajeno,
//! pre-commit que rechaza y envelope. Hermético: HOME, estado y config son del tempdir.

#[path = "captura/fx.rs"]
mod fx;

use fx::{Fx, git};
use std::process::{Command, Output};

fn exo(fx: &Fx, args: &[&str]) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_exo"))
        .args(args)
        .env("HOME", fx.dir.path())
        .env("USERPROFILE", fx.dir.path())
        .env("EXO_STATE_DIR", &fx.en.state_dir)
        .env("EXO_CONFIG", fx.dir.path().join("sin-config.toml"))
        .env_remove("EXO_KB")
        .env_remove("EXO_CAPTURA")
        .env("EXO_CAPTURA_OCIOSA_S", "1800")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}

fn corre(fx: &Fx, args: &[&str]) -> Output {
    exo(fx, args).wait_with_output().unwrap()
}

#[test]
fn ocho_barrenderos_a_la_vez_dan_ocho_entradas_commiteadas() {
    let fx = Fx::nuevo(1800);
    for i in 0..8 {
        fx.sesion_cerrada(&format!("sesion{i}"), &format!("hecho {i}"));
    }

    let hijos: Vec<_> = (0..8)
        .map(|_| exo(&fx, &["captura", "barre", "--json"]))
        .collect();
    for h in hijos {
        let o = h.wait_with_output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }

    let head = git(&fx.kb, &["show", "HEAD:log/sesiones-ana.md"]);
    assert_eq!(head.matches("\n## 20").count(), 8, "{head}");
    let libro = fx.libro();
    assert_eq!(libro.len(), 8);
    assert!(
        libro
            .iter()
            .all(|a| a["commit"] == true && a["memoria"] == "auto"),
        "{libro:?}"
    );
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
}

#[test]
fn un_index_lock_ajeno_que_se_retira_a_los_1500ms_no_pierde_el_commit() {
    let fx = Fx::nuevo(1800);
    fx.sesion_cerrada("s1", "hecho");
    // La nota debe existir antes: así el lock cae sobre el `git add`/`commit`, no sobre la creación.
    let lock = fx.kb.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let l = lock.clone();
    let retira = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        std::fs::remove_file(l).unwrap();
    });

    let o = corre(&fx, &["captura", "barre", "--json"]);
    retira.join().unwrap();

    assert!(o.status.success());
    assert_eq!(fx.libro()[0]["commit"], true);
    assert_eq!(git(&fx.kb, &["status", "--porcelain"]), "");
}

#[cfg(unix)]
#[test]
fn pre_commit_que_rechaza_deja_la_entrada_en_disco_sin_reintentar() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::nuevo(1800);
    let hook = fx.kb.join(".git/hooks/pre-commit");
    let cuenta = fx.dir.path().join("cuenta");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        format!("#!/bin/sh\necho x >> {}\nexit 1\n", cuenta.display()),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    fx.sesion_cerrada("s1", "hecho");

    let o = corre(&fx, &["captura", "barre", "--json"]);

    assert!(o.status.success());
    assert!(fx.bandeja().contains("sesión s1"));
    let a = &fx.libro()[0];
    assert_eq!(
        (a["memoria"].as_str(), a["commit"].as_bool()),
        (Some("auto"), Some(false))
    );
    assert_eq!(
        std::fs::read_to_string(cuenta).unwrap().lines().count(),
        1,
        "sin reintento"
    );
}

#[test]
fn el_commit_no_arrastra_otros_ficheros_sucios_de_la_kb() {
    let fx = Fx::nuevo(1800);
    std::fs::write(fx.kb.join("ajeno.md"), "uno\n").unwrap();
    git(&fx.kb, &["add", "ajeno.md"]);
    git(&fx.kb, &["commit", "-q", "-m", "ajeno"]);
    std::fs::write(fx.kb.join("ajeno.md"), "dos\n").unwrap();
    std::fs::write(fx.kb.join("nuevo.md"), "x\n").unwrap();
    git(&fx.kb, &["add", "nuevo.md"]);
    fx.sesion_cerrada("s1", "hecho");

    corre(&fx, &["captura", "barre"]);

    let tocados = git(&fx.kb, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(tocados.trim(), "log/sesiones-ana.md");
    let sucio = git(&fx.kb, &["status", "--porcelain"]);
    assert!(
        sucio.contains("ajeno.md") && sucio.contains("nuevo.md"),
        "{sucio}"
    );
}

#[test]
fn barre_y_tasa_emiten_envelope_y_salen_con_0_aunque_no_haya_nada() {
    let fx = Fx::nuevo(1800);

    let o = corre(
        &fx,
        &["captura", "barre", "--json", "--ahora", "no-es-fecha"],
    );
    assert!(o.status.success());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["data"]["asientos"].as_array().unwrap().len(), 0);
    assert_eq!(v["data"]["aplazados"].as_array().unwrap().len(), 0);

    let o = corre(&fx, &["captura", "tasa", "--json"]);
    assert!(o.status.success());
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["command"], "captura tasa");
    assert_eq!(v["data"]["veredicto"], "sin-datos");
    assert_eq!(v["data"]["dias"], 14);
    assert_eq!(v["data"]["activa"], true);
    assert_eq!(v["data"]["pendientes"], 0);
}

#[test]
fn tasa_cuenta_los_borradores_pendientes_y_la_captura_apagada() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "x");
    let o = Command::new(env!("CARGO_BIN_EXE_exo"))
        .args(["captura", "tasa", "--json", "--dias", "3"])
        .env("EXO_STATE_DIR", &fx.en.state_dir)
        .env("EXO_CONFIG", fx.dir.path().join("sin-config.toml"))
        .env("EXO_CAPTURA", "0")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        (
            v["data"]["pendientes"].as_u64(),
            v["data"]["activa"].as_bool()
        ),
        (Some(1), Some(false))
    );
    assert_eq!(v["data"]["dias"], 3);
}

#[test]
fn barre_usa_el_reloj_de_ahora_y_sin_el_la_hora_real() {
    let fx = Fx::nuevo(1800);
    fx.edita("s1", "src/a.txt", Some(true));
    fx.stop("s1", "x");
    let barridos = |args: &[&str]| {
        let o = corre(&fx, &[&["captura", "barre", "--json"], args].concat());
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        v["data"]["asientos"].as_array().unwrap().clone()
    };
    assert!(barridos(&["--ahora", "2020-01-01T00:00:00Z"]).is_empty());
    assert!(barridos(&[]).is_empty(), "acaba de parar: no está ociosa");
    let en_una_hora = exo::obsolescencia::formatea_rfc3339_utc(fx::ahora() + 3600);
    let a = barridos(&["--ahora", &en_una_hora]);
    assert_eq!(a[0]["ts"], en_una_hora.as_str());
}

#[test]
fn tasa_en_texto_sin_datos_no_habla_de_invalidada() {
    let fx = Fx::nuevo(1800);
    let o = corre(&fx, &["captura", "tasa"]);
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(
        t.contains("veredicto sin-datos") && !t.contains("invalidada"),
        "{t}"
    );
}
