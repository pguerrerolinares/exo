//! `exo secrets`: escaneo de la KB entera o de las líneas añadidas del index.
//! Los secretos de prueba se construyen por concatenación: ningún literal
//! completo con forma de secreto vive en el fuente.
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_exo")
}

fn token() -> String {
    format!("gh{}_{}", "p", "aB3".repeat(12))
}

fn exo(args: &[&str], kb: &Path) -> Output {
    Command::new(bin())
        .args(args)
        .arg("--kb")
        .arg(kb)
        .env("EXO_CONFIG", "C:/no-existe-jamas/config.toml")
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn kb(ficheros: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (rel, c) in ficheros {
        let r = d.path().join(rel);
        fs::create_dir_all(r.parent().unwrap()).unwrap();
        fs::write(r, c).unwrap();
    }
    d
}

fn git(dir: &Path, args: &[&str]) {
    let s = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(s.status.success(), "git {args:?}");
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

fn json(o: &Output) -> Value {
    serde_json::from_slice::<Value>(&o.stdout).unwrap()["data"].clone()
}

#[test]
fn secrets_kb_limpia_sale_0() {
    let d = kb(&[("a.md", "hola\n"), ("sub/b.md", "adiós\n")]);
    let o = exo(&["secrets"], d.path());
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&o).contains("secrets: 0 hallazgos, 0 avisos, 0 permitidas"));
}

#[test]
fn secrets_con_nivel_a_sale_3() {
    let t = token();
    let d = kb(&[("a.md", &format!("x\ntoken {t} fin\n"))]);
    let o = exo(&["secrets"], d.path());
    assert_eq!(o.status.code(), Some(3));
    let s = out(&o);
    assert!(s.contains("a.md:2 github-token ghp_…(40)"), "{s}");
    assert!(!s.contains(&t));
    assert!(!String::from_utf8_lossy(&o.stderr).contains(&t));
}

#[test]
fn secrets_solo_nivel_b_sale_0() {
    let d = kb(&[("a.md", &format!("password={}\n", "xK9mQ2vL8nR4tY7wZ3pA"))]);
    let o = exo(&["secrets"], d.path());
    assert_eq!(o.status.code(), Some(0));
    let s = out(&o);
    assert!(s.contains("aviso: a.md:1 generic-assignment"), "{s}");
    assert!(
        s.contains("secrets: 0 hallazgos, 1 avisos, 0 permitidas"),
        "{s}"
    );
}

#[test]
fn secrets_json_envelope() {
    let t = token();
    let d = kb(&[
        ("a.md", &format!("{t}\n")),
        ("b.md", &format!("password={}\n", "xK9mQ2vL8nR4tY7wZ3pA")),
        ("c.md", &format!("{t} exo:allow-secret\n")),
    ]);
    let o = exo(&["secrets", "--json"], d.path());
    assert_eq!(o.status.code(), Some(3));
    let data = json(&o);
    let f = &data["findings"][0];
    assert_eq!(f["path"], "a.md");
    assert_eq!(f["line"], 1);
    assert_eq!(f["rule"], "github-token");
    assert_eq!(f["level"], "A");
    assert_eq!(f["sample"], "ghp_…(40)");
    assert_eq!(data["warnings"][0]["rule"], "generic-assignment");
    assert_eq!(data["warnings"][0]["level"], "B");
    assert_eq!(data["allowed"], 1);
    assert_eq!(data["by_rule"]["github-token"], 1);
    assert_eq!(data["by_rule"]["generic-assignment"], 1);
    assert!(!out(&o).contains(&t));
}

#[test]
fn secrets_ignora_git_y_no_md() {
    let t = token();
    let d = kb(&[
        (".git/x.md", &t),
        ("foto.png", &t),
        ("nota.txt", &t),
        ("ok.md", "limpio\n"),
    ]);
    let o = exo(&["secrets"], d.path());
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

fn repo_con_a_viejo() -> tempfile::TempDir {
    let d = repo();
    fs::write(d.path().join("a.md"), format!("vieja {}\n", token())).unwrap();
    fs::write(d.path().join("b.md"), "uno\ndos\n").unwrap();
    commitea(d.path());
    d
}

#[test]
fn secrets_staged_solo_lineas_anadidas() {
    let d = repo_con_a_viejo();
    fs::write(d.path().join("b.md"), "uno\ndos\ntres limpia\n").unwrap();
    git(d.path(), &["add", "b.md"]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn secrets_staged_token_nuevo_sale_3() {
    let d = repo_con_a_viejo();
    let t = token();
    fs::write(d.path().join("b.md"), format!("uno\ndos\nnuevo {t}\n")).unwrap();
    git(d.path(), &["add", "b.md"]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(3));
    let s = out(&o);
    assert!(s.contains("b.md:3 github-token"), "{s}");
    assert!(!s.contains("a.md"));
}

#[test]
fn secrets_staged_nombre_no_ascii() {
    let d = repo_con_a_viejo();
    let nombre = "año — prueba.md";
    fs::write(d.path().join(nombre), format!("a\nb {}\n", token())).unwrap();
    git(d.path(), &["add", "--", nombre]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(3));
    assert!(
        out(&o).contains(&format!("{nombre}:2 github-token")),
        "{}",
        out(&o)
    );
}

fn cabecera() -> String {
    format!("-----BEGIN {} PRIVATE KEY-----", "RSA")
}

fn cuerpo() -> String {
    "QUJD".repeat(15)
}

#[test]
fn secrets_staged_pem_contigua_sale_3() {
    let d = repo();
    fs::write(d.path().join("k.md"), "uno\n").unwrap();
    commitea(d.path());
    fs::write(
        d.path().join("k.md"),
        format!("uno\n{}\n{}\n", cabecera(), cuerpo()),
    )
    .unwrap();
    git(d.path(), &["add", "k.md"]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(3));
    assert!(out(&o).contains("k.md:2 private-key"), "{}", out(&o));
}

#[test]
fn secrets_staged_pem_en_hunks_lejanos_no_dispara() {
    let d = repo();
    fs::write(d.path().join("k.md"), "a\nb\nc\nd\ne\n").unwrap();
    commitea(d.path());
    // Cabecera en el hunk de la línea 1 y base64 en el de la 5: no son contiguas.
    fs::write(
        d.path().join("k.md"),
        format!("{}\nb\nc\nd\n{}\n", cabecera(), cuerpo()),
    )
    .unwrap();
    git(d.path(), &["add", "k.md"]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn secrets_staged_marca_pasa_y_cuenta() {
    let d = repo_con_a_viejo();
    fs::write(
        d.path().join("b.md"),
        format!("uno\ndos\n{} exo:allow-secret\n", token()),
    )
    .unwrap();
    git(d.path(), &["add", "b.md"]);
    let o = exo(&["secrets", "--staged", "--json"], d.path());
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(json(&o)["allowed"], 1);
}

#[test]
fn secrets_staged_fuera_de_repo_falla_claro() {
    let d = kb(&[("a.md", "x\n")]);
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("git"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// `write append --create <args>` sobre un permalink nuevo; devuelve el exit y si la bitácora
/// existe después.
fn append_create(entrada: &str, extra: &[&str]) -> (Option<i32>, bool) {
    let d = kb(&[]);
    let work = tempfile::tempdir().unwrap();
    let db = work.path().join("idx.db");
    let conn = exo::abre_db(&db).unwrap();
    exo::schema::crea_schema(&conn).unwrap();
    drop(conn);
    let fwd = |p: &Path| p.display().to_string().replace('\\', "/");
    let config = work.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "schema_version = 1\n[kb]\npath = \"{}\"\nname = \"mi-kb\"\n[index]\ndb = \"{}\"\n[embeddings]\nmodel = \"m\"\ndims = 768\nmin_similarity = 0.35\n",
            fwd(d.path()),
            fwd(&db)
        ),
    )
    .unwrap();
    let from = work.path().join("cuerpo.txt");
    fs::write(&from, entrada).unwrap();
    let o = Command::new(bin())
        .args(["write", "append", "--create", "--from"])
        .arg(&from)
        .args(extra)
        .arg("mi-kb/log/proyecto-bitacora")
        .env("EXO_CONFIG", &config)
        .output()
        .unwrap();
    // Sin `--json`, el rechazo no saca el envelope.
    assert!(o.status.success() || out(&o).is_empty(), "{}", out(&o));
    (
        o.status.code(),
        d.path().join("log/proyecto-bitacora.md").exists(),
    )
}

#[test]
fn write_append_create_con_entrada_rechazada_no_crea_la_bitacora() {
    let larga = format!("## 2026-12-22 — tema\n{}", "- linea\n".repeat(15));
    assert_eq!(
        append_create(&format!("entrada {}\n", token()), &[]),
        (Some(3), false)
    );
    assert_eq!(append_create("## sin fecha\n- x\n", &[]), (Some(3), false));
    assert_eq!(append_create(&larga, &[]), (Some(3), false));
    // `--force` salta el formato, no los secretos.
    assert_eq!(append_create(&larga, &["--force"]), (Some(0), true));
}

/// Dos ficheros con líneas de número seguido no son un bloque: el hallazgo es del suyo.
#[test]
fn secrets_staged_atribuye_el_hallazgo_a_su_fichero() {
    let d = repo();
    fs::write(d.path().join("b.md"), "base\n").unwrap();
    commitea(d.path());
    fs::write(d.path().join("a.md"), "limpia\n").unwrap();
    fs::write(d.path().join("b.md"), format!("base\n{}\n", token())).unwrap();
    git(d.path(), &["add", "-A"]);
    let o = exo(&["secrets", "--staged", "--json"], d.path());
    let f = &json(&o)["findings"][0];
    assert_eq!(
        (f["path"].as_str(), f["line"].as_u64()),
        (Some("b.md"), Some(2))
    );
}

/// Repo con la KB en un subdirectorio: un token staged dentro (`kb/sub/n.md`)
/// y otro fuera de la KB (`otro/o.md`).
fn repo_con_kb_anidada() -> tempfile::TempDir {
    let d = repo();
    for rel in ["kb/sub/n.md", "otro/o.md", "kb/vacio/v.md"] {
        let r = d.path().join(rel);
        fs::create_dir_all(r.parent().unwrap()).unwrap();
        fs::write(r, "base\n").unwrap();
    }
    commitea(d.path());
    for rel in ["kb/sub/n.md", "otro/o.md"] {
        fs::write(d.path().join(rel), format!("base\nnuevo {}\n", token())).unwrap();
        git(d.path(), &["add", rel]);
    }
    d
}

#[test]
fn secrets_staged_kb_subdirectorio_del_repo_ve_lo_de_dentro() {
    let d = repo_con_kb_anidada();
    let o = exo(&["secrets", "--staged"], &d.path().join("kb"));
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    let s = out(&o);
    assert!(s.contains("sub/n.md:2 github-token"), "{s}");
    assert!(!s.contains("o.md"), "escaneó fuera de la KB: {s}");
}

#[test]
fn secrets_staged_kb_dos_niveles_dentro_del_repo_sale_3() {
    let d = repo_con_kb_anidada();
    let o = exo(&["secrets", "--staged"], &d.path().join("kb/sub"));
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    assert!(out(&o).contains("n.md:2 github-token"), "{}", out(&o));
}

#[test]
fn secrets_staged_kb_es_el_repo_entero_escanea_todo() {
    let d = repo_con_kb_anidada();
    let o = exo(&["secrets", "--staged"], d.path());
    assert_eq!(o.status.code(), Some(3));
    let s = out(&o);
    assert!(
        s.contains("kb/sub/n.md:2") && s.contains("otro/o.md:2"),
        "{s}"
    );
}

#[test]
fn secrets_staged_kb_anidada_sin_nada_staged_dentro_sale_0() {
    let d = repo_con_kb_anidada();
    let o = exo(&["secrets", "--staged"], &d.path().join("kb/vacio"));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

/// `exo secrets --staged --kb .` con el cwd en el repo, como lo corre el hook.
fn exo_aqui(dir: &Path) -> Output {
    Command::new(bin())
        .args(["secrets", "--staged", "--kb", "."])
        .current_dir(dir)
        .env("EXO_CONFIG", "C:/no-existe-jamas/config.toml")
        .output()
        .unwrap()
}

/// Un `.md` que git trata como binario (NUL, `-diff`, `binary`) no puede salir
/// limpio sin haberse mirado: el modo árbol sí lo ve.
fn staged_n_md(setup: impl Fn(&Path) -> Vec<u8>) -> Output {
    let d = repo();
    let contenido = setup(d.path());
    fs::write(d.path().join("n.md"), contenido).unwrap();
    git(d.path(), &["add", "n.md"]);
    exo_aqui(d.path())
}

fn con_token_en_linea_2() -> Vec<u8> {
    format!("uno\nnuevo {}\n", token()).into_bytes()
}

fn assert_ve_n2(o: &Output) {
    assert_eq!(o.status.code(), Some(3), "{}", out(o));
    assert!(out(o).contains("n.md:2 github-token"), "{}", out(o));
}

#[test]
fn secrets_staged_md_con_nul_se_mira() {
    let o = staged_n_md(|_| {
        let mut c = con_token_en_linea_2();
        c.extend_from_slice(b"\0final\n");
        c
    });
    assert_ve_n2(&o);
}

#[test]
fn secrets_staged_md_con_gitattributes_sin_diff_se_mira() {
    let o = staged_n_md(|d| {
        fs::write(d.join(".gitattributes"), "*.md -diff\n").unwrap();
        con_token_en_linea_2()
    });
    assert_ve_n2(&o);
}

#[test]
fn secrets_staged_md_con_gitattributes_binary_se_mira() {
    let o = staged_n_md(|d| {
        fs::write(d.join(".gitattributes"), "*.md binary\n").unwrap();
        con_token_en_linea_2()
    });
    assert_ve_n2(&o);
}

/// Renombre puro de una nota con deuda vieja: no hay líneas añadidas.
#[test]
fn secrets_staged_git_mv_puro_no_bloquea() {
    for (viejo, nuevo) in [("a.md", "b.md"), ("año — vieja.md", "año — nueva.md")] {
        let d = repo();
        fs::write(d.path().join(viejo), format!("x\nvieja {}\ny\n", token())).unwrap();
        commitea(d.path());
        git(d.path(), &["mv", "--", viejo, nuevo]);
        let o = exo_aqui(d.path());
        assert_eq!(o.status.code(), Some(0), "{viejo}: {}", out(&o));
    }
}

#[test]
fn secrets_staged_git_mv_mas_linea_nueva_ve_la_nueva() {
    for (viejo, nuevo) in [("a.md", "b.md"), ("año — vieja.md", "año — nueva.md")] {
        let d = repo();
        fs::write(d.path().join(viejo), format!("x\nvieja {}\ny\n", token())).unwrap();
        commitea(d.path());
        git(d.path(), &["mv", "--", viejo, nuevo]);
        let nueva = format!("x\nvieja {}\ny\nnueva {}\n", token(), token());
        fs::write(d.path().join(nuevo), nueva).unwrap();
        git(d.path(), &["add", "--", nuevo]);
        let o = exo_aqui(d.path());
        assert_eq!(o.status.code(), Some(3), "{viejo}: {}", out(&o));
        let s = out(&o);
        assert!(s.contains(&format!("{nuevo}:4 github-token")), "{s}");
        assert!(!s.contains(":2 "), "contó la deuda vieja: {s}");
    }
}

/// Un fichero que ENTRA en lo vigilado (la ruta vieja no era `.md`) es todo
/// añadido, aunque git lo empareje como renombre.
#[test]
fn secrets_staged_txt_a_md_con_token_viejo_sale_3() {
    let d = repo();
    fs::write(d.path().join("a.txt"), format!("x\nvieja {}\n", token())).unwrap();
    commitea(d.path());
    git(d.path(), &["mv", "a.txt", "a.md"]);
    let o = exo_aqui(d.path());
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    assert!(out(&o).contains("a.md:2 github-token"), "{}", out(&o));
}

#[test]
fn secrets_staged_md_desde_fuera_de_la_kb_anidada_sale_3() {
    let d = repo();
    for rel in ["kb/base.md", "otro/a.md"] {
        let r = d.path().join(rel);
        fs::create_dir_all(r.parent().unwrap()).unwrap();
        fs::write(r, format!("x\nvieja {}\n", token())).unwrap();
    }
    commitea(d.path());
    git(d.path(), &["mv", "otro/a.md", "kb/a.md"]);
    let o = Command::new(bin())
        .args(["secrets", "--staged", "--kb", "."])
        .current_dir(d.path().join("kb"))
        .env("EXO_CONFIG", "C:/no-existe-jamas/config.toml")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    assert!(out(&o).contains("a.md:2 github-token"), "{}", out(&o));
}

#[cfg(unix)]
#[test]
fn secrets_staged_cambio_de_tipo_symlink_a_fichero_se_mira() {
    let d = repo();
    std::os::unix::fs::symlink("destino", d.path().join("n.md")).unwrap();
    commitea(d.path());
    fs::remove_file(d.path().join("n.md")).unwrap();
    fs::write(d.path().join("n.md"), format!("x\nnuevo {}\n", token())).unwrap();
    git(d.path(), &["add", "n.md"]);
    let o = exo_aqui(d.path());
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    assert!(out(&o).contains("n.md:2 github-token"), "{}", out(&o));
}

/// La salida que dice cómo desbloquear la escribe el engine, no el hook.
#[test]
fn secrets_rechazo_nombra_la_marca_solo_con_exit_3() {
    let con = kb(&[("a.md", &format!("x\n{}\n", token()))]);
    let o = exo(&["secrets"], con.path());
    assert_eq!(o.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("exo:allow-secret"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let sin = kb(&[("a.md", "limpio\n")]);
    let o = exo(&["secrets"], sin.path());
    assert_eq!(o.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&o.stderr).contains("exo:allow-secret"));
}
