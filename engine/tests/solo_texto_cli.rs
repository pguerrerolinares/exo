//! `[embeddings] enabled = false`: índice solo de texto, sin tocar el modelo.
mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Caso {
    dir: tempfile::TempDir,
    kb: PathBuf,
    db: PathBuf,
    cfg: PathBuf,
}

fn caso() -> Caso {
    let dir = tempfile::tempdir().unwrap();
    let (kb, db, cfg) = (
        dir.path().join("kb"),
        dir.path().join("i.db"),
        dir.path().join("config.toml"),
    );
    std::fs::create_dir(&kb).unwrap();
    std::fs::write(
        kb.join("a.md"),
        "---\npermalink: kb/a\ntitle: A\n---\nel trinquete de presupuestos\n",
    )
    .unwrap();
    let c = Caso { dir, kb, db, cfg };
    activa(&c, false);
    c
}

fn activa(c: &Caso, si: bool) {
    let texto = common::render_config(&c.kb, "kb", &c.db)
        .replace("[embeddings]\n", &format!("[embeddings]\nenabled = {si}\n"));
    std::fs::write(&c.cfg, texto).unwrap();
}

/// Caché de HF vacía y endpoint muerto: cargar el modelo sería un error visible.
fn exo_sin_modelo(c: &Caso, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exo"))
        .args(args)
        .env("EXO_CONFIG", &c.cfg)
        .env("HF_HOME", c.dir.path().join("hf"))
        .env("HF_ENDPOINT", "http://127.0.0.1:1")
        .output()
        .unwrap()
}

fn ok(s: &Output) -> serde_json::Value {
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
    serde_json::from_slice(&s.stdout).unwrap()
}

fn cuenta(db: &Path, tabla: &str) -> i64 {
    exo::abre_db(db)
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {tabla}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn indexa_y_busca_sin_modelo() {
    let c = caso();
    let v = ok(&exo_sin_modelo(&c, &["index", "--json"]));
    assert_eq!(v["data"]["indexed"], 1);
    assert_eq!(v["data"]["chunks_embedded"], 0);
    assert_eq!(cuenta(&c.db, "trozos"), 1);
    assert_eq!(cuenta(&c.db, "vectores"), 0);

    // El default (hybrid) sirve texto y lo avisa.
    let v = ok(&exo_sin_modelo(&c, &["search", "trinquete", "--json"]));
    assert_eq!(v["data"]["results"][0]["permalink"], "kb/a");
    assert!(
        v["data"]["warnings"][0]
            .as_str()
            .unwrap()
            .contains("solo de texto"),
        "{v}"
    );

    let v = ok(&exo_sin_modelo(&c, &["index", "--json"]));
    assert_eq!(v["data"]["skipped"], 1, "sin cambios no se rehace nada");
}

/// Reactivar los embeddings no puede dejar la nota sin vectores para siempre:
/// su mtime no ha cambiado, pero tiene trozos pendientes.
#[test]
fn reactivar_embeddings_reclama_las_notas_sin_vectores() {
    let c = caso();
    ok(&exo_sin_modelo(&c, &["index", "--json"]));
    activa(&c, true);
    let s = exo_sin_modelo(&c, &["index", "--json"]);
    assert!(!s.status.success(), "debe intentar embeber, no saltarla");
    let err = String::from_utf8_lossy(&s.stderr);
    assert!(err.contains("model.onnx"), "{err}");
}

/// Pasar a solo texto conserva los vectores de los trozos que no cambian.
#[test]
#[ignore = "carga el modelo ONNX"]
fn alternar_modos_completa_y_conserva_vectores() {
    let c = caso();
    ok(&exo_sin_modelo(&c, &["index", "--json"]));
    activa(&c, true);
    let con_modelo = || {
        Command::new(env!("CARGO_BIN_EXE_exo"))
            .args(["index", "--json"])
            .env("EXO_CONFIG", &c.cfg)
            .output()
            .unwrap()
    };
    assert_eq!(ok(&con_modelo())["data"]["chunks_embedded"], 1);
    assert_eq!(cuenta(&c.db, "vectores"), 1);

    activa(&c, false);
    std::fs::write(
        c.kb.join("a.md"),
        "---\npermalink: kb/a\ntitle: A2\n---\nel trinquete de presupuestos\n",
    )
    .unwrap();
    let v = ok(&exo_sin_modelo(&c, &["index", "--json"]));
    assert_eq!(v["data"]["chunks_reused"], 1);
    assert_eq!(cuenta(&c.db, "vectores"), 1);
}
