//! Un `[uso]` con errata no rompe los comandos (solo afecta a hooks), pero `exo config`
//! y `exo doctor` lo muestran. `EXO_MAPA_CAP` ilegible se avisa y se ignora.

use exo::config::{Uso, carga_desde, uso_con_error};
use exo::doctor::{Entorno, Estado, analiza};
use std::path::Path;
use std::process::Command;

const BASE: &str = "schema_version = 1\n[kb]\npath = \"C:/kb/demo\"\nname = \"demo\"\n\
                    [index]\ndb = \"~/.exo/index.db\"\n\
                    [embeddings]\nmodel = \"m/x\"\ndims = 768\nmin_similarity = 0.35\n";

fn config(dir: &Path, uso: &str) -> std::path::PathBuf {
    let p = dir.join("config.toml");
    std::fs::write(&p, format!("{BASE}{uso}")).unwrap();
    p
}

#[test]
fn clave_desconocida_en_uso_cae_a_defaults_con_error_y_no_rompe_carga() {
    let d = tempfile::tempdir().unwrap();
    let p = config(d.path(), "[uso]\ncompromiso = true\nbloquea = true\n");
    let (uso, err) = uso_con_error(&p);
    assert_eq!(uso, Uso::default());
    assert!(err.unwrap().contains("bloquea"));
    let cfg = carga_desde(&p).expect("los comandos no se rompen por [uso]");
    assert_eq!(cfg.uso, Uso::default());
    assert!(cfg.uso_error.unwrap().starts_with("[uso]:"));
}

#[test]
fn uso_valido_no_trae_error() {
    let d = tempfile::tempdir().unwrap();
    let p = config(d.path(), "[uso]\ncompromiso = true\n");
    let cfg = carga_desde(&p).unwrap();
    assert!(cfg.uso.compromiso);
    assert_eq!(cfg.uso_error, None);
}

#[test]
fn exo_config_sale_bien_y_muestra_el_error_de_uso() {
    let d = tempfile::tempdir().unwrap();
    let p = config(d.path(), "[uso]\nmapa = \"si\"\n");
    let bin = env!("CARGO_BIN_EXE_exo");
    let json = Command::new(bin)
        .args(["config", "--json"])
        .env("EXO_CONFIG", &p)
        .env_remove("EXO_MAPA_CAP")
        .output()
        .unwrap();
    assert!(json.status.success());
    let v: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(
        v["data"]["uso"]["error"]
            .as_str()
            .unwrap()
            .contains("[uso]")
    );
    assert_eq!(v["data"]["uso"]["mapa"], true, "defaults");

    let txt = Command::new(bin)
        .arg("config")
        .env("EXO_CONFIG", &p)
        .env("EXO_MAPA_CAP", "6k")
        .output()
        .unwrap();
    assert!(txt.status.success());
    let t = String::from_utf8_lossy(&txt.stdout);
    assert!(t.contains("uso.error"), "{t}");
    assert!(t.contains("EXO_MAPA_CAP=`6k`"), "{t}");
}

fn entorno(dir: &Path, config: std::path::PathBuf) -> Entorno {
    let home = dir.join("home");
    Entorno {
        rutas: exo::state::Rutas::resuelve(&home, |_| None),
        config,
        cache_hf: home.join(".cache"),
        codex_home: home.join(".codex"),
        home,
        path: String::new(),
        kb: None,
        db: None,
        git_bash_path: None,
    }
}

#[test]
fn doctor_marca_uso_invalido_como_fail_y_valido_como_ok() {
    let d = tempfile::tempdir().unwrap();
    let mal = config(d.path(), "[uso]\nmapa_cap = \"mucho\"\n");
    let informe = analiza(&entorno(d.path(), mal));
    let c = informe
        .checks
        .iter()
        .find(|c| c.id == "uso_config")
        .unwrap();
    assert_eq!(c.estado, Estado::Fail);
    assert!(c.detalle.contains("mapa_cap"), "{}", c.detalle);

    let bien = config(d.path(), "[uso]\nmapa_cap = 3000\n");
    let informe = analiza(&entorno(d.path(), bien));
    let c = informe
        .checks
        .iter()
        .find(|c| c.id == "uso_config")
        .unwrap();
    assert_eq!(c.estado, Estado::Ok);

    let informe = analiza(&entorno(d.path(), d.path().join("no-existe.toml")));
    let c = informe
        .checks
        .iter()
        .find(|c| c.id == "uso_config")
        .unwrap();
    assert_eq!(c.estado, Estado::Na);
}

#[test]
fn seams_separa_mapa_cap_legible_de_ilegible() {
    use std::ffi::OsString;
    let con = |v: &'static str| {
        exo::state::Seams::resuelve(move |k| (k == "EXO_MAPA_CAP").then(|| OsString::from(v)))
    };
    let ok = con(" 3000 ");
    assert_eq!((ok.mapa_cap, ok.mapa_cap_invalido), (Some(3000), None));
    let mal = con("6k");
    assert_eq!(mal.mapa_cap, None);
    assert_eq!(mal.mapa_cap_invalido.as_deref(), Some("6k"));
    let ausente = exo::state::Seams::resuelve(|_| None);
    assert_eq!((ausente.mapa_cap, ausente.mapa_cap_invalido), (None, None));
}
