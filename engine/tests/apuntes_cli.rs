//! `exo captura vista` contra el binario real: solo lee.

use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn vista_json_entrega_y_no_escribe_nada() {
    let d = tempfile::tempdir().unwrap();
    let kb = d.path().join("kb");
    let repo = d.path().join("proyecto");
    let state = d.path().join("state");
    std::fs::create_dir_all(kb.join("log")).unwrap();
    std::fs::create_dir_all(&repo).unwrap();
    for dir in [&kb, &repo] {
        git(dir, &["init", "-q"]);
        git(dir, &["config", "user.email", "ana@example.com"]);
        git(dir, &["config", "user.name", "Ana"]);
    }
    std::fs::write(repo.join("a.txt"), "x").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "añade a"]);
    let hoy = exo::obsolescencia::formatea_rfc3339_utc(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
    );
    std::fs::write(
        kb.join("log/sesiones-ana.md"),
        format!(
            "# Sesiones\n\n## {} — sesión aaaaaaaa en proyecto\ncommits:\n- añade a\nficheros: a.txt\ncierre: Hecho A\n",
            &hoy[..10]
        ),
    )
    .unwrap();
    git(&kb, &["add", "log"]);
    git(&kb, &["commit", "-q", "-m", "bandeja"]);

    let o = Command::new(env!("CARGO_BIN_EXE_exo"))
        .args(["captura", "vista", "--json", "--dir"])
        .arg(&repo)
        .env("HOME", d.path())
        .env("USERPROFILE", d.path())
        .env("EXO_STATE_DIR", &state)
        .env("EXO_CONFIG", d.path().join("sin-config.toml"))
        .env("EXO_KB", &kb)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["command"], "captura vista");
    assert!(j["data"]["entregadas"].as_u64().unwrap() >= 1, "{j}");
    assert!(
        j["data"]["bloque"]
            .as_str()
            .unwrap()
            .contains("ficheros: a.txt"),
        "{j}"
    );
    assert_eq!(git(&kb, &["status", "--porcelain"]), "");
    assert!(!state.join("entrega-log.jsonl").exists());
}
