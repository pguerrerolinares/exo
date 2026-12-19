//! `gitx::lineas_anadidas_staged`: las líneas añadidas del index de git de los
//! `.md`, con su número en el fichero staged. Repos temporales reales.
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let s = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        s.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&s.stderr)
    );
}

fn repo() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q"]);
    git(d.path(), &["config", "user.email", "t@t"]);
    git(d.path(), &["config", "user.name", "t"]);
    d
}

fn commitea(d: &Path) {
    git(d, &["add", "-A"]);
    git(d, &["commit", "-q", "-m", "base"]);
}

#[test]
fn lineas_anadidas_staged_linea_que_parece_cabecera() {
    let d = repo();
    std::fs::write(d.path().join("x.md"), "uno\ndos\n").unwrap();
    commitea(d.path());
    std::fs::write(d.path().join("x.md"), "uno\n++ b/x.md\n@@ -1 +1 @@\ndos\n").unwrap();
    git(d.path(), &["add", "x.md"]);
    let v = exo::gitx::lineas_anadidas_staged(d.path()).unwrap();
    assert_eq!(
        v,
        vec![
            ("x.md".to_string(), 2, "++ b/x.md".to_string()),
            ("x.md".to_string(), 3, "@@ -1 +1 @@".to_string()),
        ]
    );
}

#[test]
fn lineas_anadidas_staged_numera_bien() {
    let d = repo();
    let base: String = (1..=10).map(|i| format!("l{i}\n")).collect();
    std::fs::write(d.path().join("n.md"), &base).unwrap();
    commitea(d.path());
    // Primer hunk inserta 2 líneas tras l1; el segundo inserta tras l9.
    let nuevo = base
        .replace("l1\n", "l1\nA\nB\n")
        .replace("l9\n", "l9\nC\n");
    std::fs::write(d.path().join("n.md"), nuevo).unwrap();
    git(d.path(), &["add", "n.md"]);
    let v = exo::gitx::lineas_anadidas_staged(d.path()).unwrap();
    assert_eq!(
        v,
        vec![
            ("n.md".to_string(), 2, "A".to_string()),
            ("n.md".to_string(), 3, "B".to_string()),
            ("n.md".to_string(), 12, "C".to_string()),
        ]
    );
}

#[test]
fn lineas_anadidas_staged_fichero_nuevo_y_ruta_con_espacios() {
    let d = repo();
    std::fs::write(d.path().join("base.md"), "x\n").unwrap();
    commitea(d.path());
    let nombre = "año — con espacios.md";
    std::fs::write(d.path().join(nombre), "uno\ndos\ntres\n").unwrap();
    std::fs::write(d.path().join("foto.png"), "no md\n").unwrap();
    git(d.path(), &["add", "--all", "--", nombre, "foto.png"]);
    let v = exo::gitx::lineas_anadidas_staged(d.path()).unwrap();
    assert_eq!(
        v,
        vec![
            (nombre.to_string(), 1, "uno".to_string()),
            (nombre.to_string(), 2, "dos".to_string()),
            (nombre.to_string(), 3, "tres".to_string()),
        ]
    );
}

// issue 291: sin `-z` git entrecomilla los nombres no ASCII y el filtro `.md`
// los descartaba; sin `--relative` una KB en subdirectorio daba rutas que no
// resuelven contra ella.
#[test]
fn md_staged_nota_con_tilde_y_raya() {
    let d = repo();
    std::fs::write(d.path().join("base.md"), "x\n").unwrap();
    commitea(d.path());
    std::fs::write(d.path().join("año — nota.md"), "hola\n").unwrap();
    git(d.path(), &["add", "-A"]);
    let v = exo::gitx::md_staged(d.path()).unwrap();
    assert_eq!(v, vec!["año — nota.md".to_string()]);
}

#[test]
fn md_staged_kb_en_subdirectorio_da_rutas_relativas() {
    let d = repo();
    std::fs::create_dir_all(d.path().join("kb/sub")).unwrap();
    std::fs::write(d.path().join("kb/base.md"), "x\n").unwrap();
    commitea(d.path());
    std::fs::write(d.path().join("kb/sub/n.md"), "hola\n").unwrap();
    std::fs::write(d.path().join("fuera.md"), "hola\n").unwrap();
    git(d.path(), &["add", "-A"]);
    let v = exo::gitx::md_staged(&d.path().join("kb")).unwrap();
    assert_eq!(v, vec!["sub/n.md".to_string()]);
}
