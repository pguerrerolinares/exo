//! `exo rules` contra el binario real, con KB y repos git en tempfile.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_exo")
}

struct Mundo {
    dir: tempfile::TempDir,
    cfg: PathBuf,
}

impl Mundo {
    fn nuevo() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("gitconfig-vacio");
        std::fs::write(&cfg, "").unwrap();
        std::fs::create_dir_all(dir.path().join("kb/projects")).unwrap();
        Mundo { dir, cfg }
    }

    fn kb(&self) -> PathBuf {
        self.dir.path().join("kb")
    }

    fn nota(&self, rel: &str, contenido: &str) {
        let p = self.kb().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, contenido).unwrap();
    }

    fn git(&self, dir: &Path, args: &[&str]) {
        let s = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", &self.cfg)
            .env("GIT_CONFIG_SYSTEM", &self.cfg)
            .env("GIT_AUTHOR_NAME", "f")
            .env("GIT_AUTHOR_EMAIL", "f@k.local")
            .env("GIT_COMMITTER_NAME", "f")
            .env("GIT_COMMITTER_EMAIL", "f@k.local")
            .output()
            .unwrap();
        assert!(s.status.success(), "git {args:?}");
    }

    fn repo(&self, nombre: &str) -> PathBuf {
        let r = self.dir.path().join(nombre);
        std::fs::create_dir_all(r.join("a/b")).unwrap();
        self.git(&r, &["init", "-q"]);
        std::fs::write(r.join("f"), "x").unwrap();
        self.git(&r, &["add", "f"]);
        self.git(&r, &["commit", "-q", "-m", "i"]);
        r
    }

    fn rules(&self, cwd: &Path) -> Value {
        self.rules_con(cwd, &self.kb(), None)
    }

    fn rules_con(&self, cwd: &Path, kb: &Path, techo: Option<&Path>) -> Value {
        let o = self.ejecuta(cwd, kb, techo);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let linea = String::from_utf8(o.stdout).unwrap();
        assert_eq!(linea.trim().lines().count(), 1);
        serde_json::from_str(linea.trim()).unwrap()
    }

    fn ejecuta(&self, cwd: &Path, kb: &Path, techo: Option<&Path>) -> std::process::Output {
        let mut c = Command::new(bin());
        c.args(["rules", "--json", "--kb"])
            .arg(kb)
            .arg("--cwd")
            .arg(cwd)
            .env("GIT_CONFIG_GLOBAL", &self.cfg)
            .env("GIT_CONFIG_SYSTEM", &self.cfg);
        if let Some(t) = techo {
            c.env("GIT_CEILING_DIRECTORIES", t);
        }
        c.output().unwrap()
    }
}

fn data(v: &Value) -> &Value {
    &v["data"]
}

#[test]
fn ok_por_slug() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/Foo bar.md",
        "---\nslug: FOO\n---\n# x\n## Reglas duras\n- uno\n- dos\n",
    );
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["repo"], "foo");
    assert_eq!(data(&v)["note"], "projects/Foo bar.md");
    assert_eq!(data(&v)["rules"], serde_json::json!(["uno", "dos"]));
}

#[test]
fn slug_con_comillas() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/otro.md",
        "---\nslug: \"foo\"\n---\n## Reglas duras\n- uno\n",
    );
    assert_eq!(data(&m.rules(&r))["status"], "ok");
}

#[test]
fn ok_por_stem_con_raya() {
    let m = Mundo::nuevo();
    let r = m.repo("exo");
    m.nota(
        "projects/exo — framework.md",
        "# x\n## Reglas duras\n- uno\n",
    );
    assert_eq!(data(&m.rules(&r))["status"], "ok");
}

#[test]
fn desde_subdirectorio_y_worktree() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras\n- uno\n");
    assert_eq!(data(&m.rules(&r.join("a/b")))["repo"], "foo");
    let wt = m.dir.path().join("lejos-wt");
    m.git(&r, &["worktree", "add", "-q", wt.to_str().unwrap()]);
    let v = m.rules(&wt);
    assert_eq!(data(&v)["repo"], "foo");
    assert_eq!(data(&v)["status"], "ok");
}

#[test]
fn sin_git() {
    let m = Mundo::nuevo();
    let d = m.dir.path().join("vacio");
    std::fs::create_dir_all(&d).unwrap();
    let v = m.rules_con(&d, &m.kb(), Some(m.dir.path()));
    assert_eq!(data(&v)["status"], "skip");
    assert_eq!(data(&v)["reason"], "sin_git");
    assert!(data(&v)["repo"].is_null());
}

#[test]
fn sin_nota() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "sin_nota");
    assert_eq!(data(&v)["repo"], "foo");
}

#[test]
fn cwd_dentro_de_la_kb_es_un_repo_mas() {
    let m = Mundo::nuevo();
    m.git(&m.kb(), &["init", "-q"]);
    let v = m.rules(&m.kb());
    assert_eq!(data(&v)["reason"], "sin_nota");
    assert_eq!(data(&v)["repo"], "kb");
}

#[test]
fn subcarpeta_no_compite() {
    let m = Mundo::nuevo();
    let r = m.repo("pm");
    m.nota(
        "projects/pm.md",
        "---\nslug: pm\n---\n## Reglas duras\n- a\n",
    );
    m.nota("projects/pm/pm — guía.md", "## Reglas duras\n- b\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["note"], "projects/pm.md");
}

#[test]
fn slug_desempata_frente_a_stem() {
    // Nota canon con slug + nota hermana partida que solo casa por stem.
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/foo — canon.md",
        "---\nslug: foo\n---\n## Reglas duras\n- a\n",
    );
    m.nota("projects/foo — reglas android.md", "## Reglas duras\n- b\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["note"], "projects/foo — canon.md");
    assert_eq!(data(&v)["rules"], serde_json::json!(["a"]));
}

#[test]
fn repos_resuelve_cada_repo_de_la_lista_flow_y_bloque() {
    let m = Mundo::nuevo();
    m.nota(
        "projects/canon.md",
        "---\nrepos: [a/x, \"a/Y\"]\n---\n## Reglas duras\n- a\n",
    );
    m.nota(
        "projects/otra.md",
        "---\nrepos:\n  - b/z\n  - 'b/w'\ntitle: t\n---\n## Reglas duras\n- b\n",
    );
    for (repo, nota) in [
        ("x", "projects/canon.md"),
        ("y", "projects/canon.md"),
        ("z", "projects/otra.md"),
        ("w", "projects/otra.md"),
    ] {
        let v = m.rules(&m.repo(repo));
        assert_eq!(data(&v)["status"], "ok", "{repo}");
        assert_eq!(data(&v)["note"], nota, "{repo}");
    }
}

#[test]
fn repos_como_url_con_git_o_barra_final() {
    let m = Mundo::nuevo();
    m.nota(
        "projects/canon.md",
        "---\nrepos:\n  - https://github.com/o/uno.git\n  - https://github.com/o/dos/\n---\n## Reglas duras\n- a\n",
    );
    for repo in ["uno", "dos"] {
        let v = m.rules(&m.repo(repo));
        assert_eq!(data(&v)["status"], "ok", "{repo}");
        assert_eq!(data(&v)["note"], "projects/canon.md", "{repo}");
    }
}

#[test]
fn slug_gana_a_repos_y_repos_gana_a_stem() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/a.md",
        "---\nrepos: [o/foo]\n---\n## Reglas duras\n- a\n",
    );
    m.nota(
        "projects/b.md",
        "---\nslug: foo\n---\n## Reglas duras\n- b\n",
    );
    m.nota("projects/foo.md", "## Reglas duras\n- c\n");
    assert_eq!(data(&m.rules(&r))["note"], "projects/b.md");
    std::fs::remove_file(m.kb().join("projects/b.md")).unwrap();
    assert_eq!(data(&m.rules(&r))["note"], "projects/a.md");
}

#[test]
fn ambigua_por_repos() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/a.md",
        "---\nrepos: [o/foo]\n---\n## Reglas duras\n- a\n",
    );
    m.nota(
        "projects/b.md",
        "---\nrepos:\n  - p/foo\n---\n## Reglas duras\n- b\n",
    );
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "ambigua");
    assert_eq!(
        data(&v)["candidates"],
        serde_json::json!(["projects/a.md", "projects/b.md"])
    );
}

#[test]
fn ambigua_por_stem() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo — x.md", "## Reglas duras\n- a\n");
    m.nota("projects/foo.md", "## Reglas duras\n- b\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "ambigua");
    assert_eq!(
        data(&v)["candidates"],
        serde_json::json!(["projects/foo — x.md", "projects/foo.md"])
    );
}

#[test]
fn ambigua_por_slug() {
    // Dos slugs iguales empatan; el stem de una tercera no entra en la lista.
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/x.md",
        "---\nslug: foo\n---\n## Reglas duras\n- a\n",
    );
    m.nota(
        "projects/y.md",
        "---\nslug: foo\n---\n## Reglas duras\n- b\n",
    );
    m.nota("projects/foo.md", "## Reglas duras\n- c\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "ambigua");
    assert_eq!(
        data(&v)["candidates"],
        serde_json::json!(["projects/x.md", "projects/y.md"])
    );
}

#[test]
fn sin_seccion_y_seccion_vacia() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "# x\n- suelta\n");
    assert_eq!(data(&m.rules(&r))["reason"], "sin_seccion");
    m.nota("projects/foo.md", "## Reglas duras\nsolo prosa\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "seccion_vacia");
    assert!(!v.to_string().contains("solo prosa"));
}

#[test]
fn seccion_hasta_siguiente_h2_y_crlf() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/foo.md",
        "## Reglas duras\r\n- a\r\nprosa\r\n-x\r\n- b\r\n## Otra\r\n- x\r\n",
    );
    let v = m.rules(&r);
    assert_eq!(data(&v)["rules"], serde_json::json!(["a", "b"]));
    assert_eq!(
        data(&v)["ignored_lines"],
        serde_json::json!(["prosa", "-x"])
    );
}

#[test]
fn encabezado_exacto() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras (borrador)\n- a\n");
    assert_eq!(data(&m.rules(&r))["reason"], "sin_seccion");
}

fn con_reglas(prefijo: &str, n: usize) -> String {
    let mut s = String::from("## Reglas duras\n");
    for i in 1..=n {
        s.push_str(&format!("- {prefijo}{i}\n"));
    }
    s
}

fn lista(prefijo: &str, n: usize) -> Value {
    (1..=n).map(|i| format!("{prefijo}{i}")).collect()
}

#[test]
fn excede_cap_entrega_las_diez_primeras() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", &con_reglas("r", 12));
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["rules"], lista("r", 10));
    assert_eq!(data(&v)["truncated"], 2);
    m.nota("projects/foo.md", &con_reglas("r", 10));
    assert_eq!(data(&m.rules(&r))["truncated"], 0);
}

#[test]
fn nota_en_subdirectorio_resuelve_por_slug() {
    let m = Mundo::nuevo();
    let r = m.repo("code-graph-engine");
    m.nota(
        "projects/cge/cge — motor.md",
        "---\nslug: code-graph-engine\n---\n## Reglas duras\n- a\n",
    );
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["note"], "projects/cge/cge — motor.md");
}

#[test]
fn subdirectorio_por_stem() {
    let m = Mundo::nuevo();
    let r = m.repo("pm");
    m.nota("projects/pm/pm — guía.md", "## Reglas duras\n- a\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["note"], "projects/pm/pm — guía.md");
}

#[test]
fn note_relativa_con_kb_relativa() {
    let m = Mundo::nuevo();
    let r = m.repo("pm");
    m.nota("projects/pm/pm — guía.md", "## Reglas duras\n- a\n");
    let o = Command::new(bin())
        .args(["rules", "--json", "--kb", "kb", "--cwd"])
        .arg(&r)
        .current_dir(m.dir.path())
        .env("GIT_CONFIG_GLOBAL", &m.cfg)
        .env("GIT_CONFIG_SYSTEM", &m.cfg)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(data(&v)["note"], "projects/pm/pm — guía.md");
}

#[test]
fn ambigua_entre_raiz_y_subdirectorio() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras\n- a\n");
    m.nota("projects/x/foo — b.md", "## Reglas duras\n- b\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "skip");
    assert_eq!(data(&v)["reason"], "ambigua");
    assert_eq!(
        data(&v)["candidates"],
        serde_json::json!(["projects/foo.md", "projects/x/foo — b.md"])
    );
}

#[test]
fn dos_niveles_no_cuentan() {
    let m = Mundo::nuevo();
    m.nota("projects/pm/pm — guía.md", "## Reglas duras\n- a\n");
    m.nota("projects/a/b/foo.md", "## Reglas duras\n- b\n");
    let pm = m.repo("pm");
    assert_eq!(data(&m.rules(&pm))["status"], "ok");
    let foo = m.repo("foo");
    let v = m.rules(&foo);
    assert_eq!(data(&v)["status"], "skip");
    assert_eq!(data(&v)["reason"], "sin_nota");
}

#[test]
fn global_llega_con_ok() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras\n- a\n");
    m.nota("core/reglas-duras.md", "## Reglas duras\n- g1\n- g2\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["global"], serde_json::json!(["g1", "g2"]));
}

#[test]
fn global_llega_con_skip() {
    let m = Mundo::nuevo();
    m.nota("core/reglas-duras.md", "## Reglas duras\n- g1\n");
    let r = m.repo("foo");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "skip");
    assert_eq!(data(&v)["reason"], "sin_nota");
    assert_eq!(data(&v)["global"], serde_json::json!(["g1"]));
    let d = m.dir.path().join("vacio");
    std::fs::create_dir_all(&d).unwrap();
    let v = m.rules_con(&d, &m.kb(), Some(m.dir.path()));
    assert_eq!(data(&v)["reason"], "sin_git");
    assert_eq!(data(&v)["global"], serde_json::json!(["g1"]));
}

#[test]
fn global_ausente_es_lista_vacia() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    let v = m.rules(&r);
    assert_eq!(data(&v)["reason"], "sin_nota");
    assert_eq!(data(&v)["global"], serde_json::json!([]));
    assert_eq!(data(&v)["truncated"], 0);
    m.nota("projects/foo.md", "## Reglas duras\n- a\n");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["global"], serde_json::json!([]));
    assert_eq!(data(&v)["truncated"], 0);
}

#[test]
fn global_ilegible_es_error_del_engine() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    std::fs::create_dir_all(m.kb().join("core/reglas-duras.md")).unwrap();
    let o = m.ejecuta(&r, &m.kb(), None);
    assert!(!o.status.success(), "global ilegible debe ser exit != 0");
}

#[test]
fn global_recorta_al_cap() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", &con_reglas("r", 12));
    m.nota("core/reglas-duras.md", &con_reglas("g", 11));
    let v = m.rules(&r);
    assert_eq!(data(&v)["rules"], lista("r", 10));
    assert_eq!(data(&v)["global"], lista("g", 10));
    assert_eq!(data(&v)["truncated"], 3);
}

#[test]
fn envelope_rules() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    let v = m.rules(&r);
    assert_eq!(v["command"], "rules");
    assert_eq!(v["schema_version"], 2);
}

#[test]
fn texto_sin_json() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras\n- a\n");
    let o = Command::new(bin())
        .args(["rules", "--kb"])
        .arg(m.kb())
        .arg("--cwd")
        .arg(&r)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ok foo: 1 reglas\n");
}

#[test]
fn git_que_no_arranca_es_error_del_engine_no_sin_git() {
    let m = Mundo::nuevo();
    let vacio = m.dir.path().join("path-vacio");
    std::fs::create_dir_all(&vacio).unwrap();
    let o = Command::new(bin())
        .args(["rules", "--json", "--kb"])
        .arg(m.kb())
        .arg("--cwd")
        .arg(m.dir.path())
        .env("PATH", &vacio)
        // Sin ningún `.git` el lector ya sabe que no hay repo; esto obliga a preguntar a git.
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(!o.status.success(), "git ausente debe ser exit != 0");
    assert!(!String::from_utf8_lossy(&o.stdout).contains("sin_git"));
}

#[test]
fn kb_sin_projects_es_error_del_engine() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    for kb in [
        m.dir.path().join("no-existe"),
        m.dir.path().join("vacio-kb"),
    ] {
        std::fs::create_dir_all(m.dir.path().join("vacio-kb")).unwrap();
        let o = m.ejecuta(&r, &kb, None);
        assert!(!o.status.success(), "KB sin projects/ debe ser exit != 0");
        assert!(!String::from_utf8_lossy(&o.stdout).contains("sin_nota"));
    }
}

#[test]
fn git_roto_dentro_de_un_repo_es_error_no_sin_git() {
    let m = Mundo::nuevo();
    let roto = m.dir.path().join("roto");
    std::fs::create_dir_all(roto.join("sub")).unwrap();
    std::fs::write(roto.join(".git"), "gitdir: /no/existe\n").unwrap();
    let o = m.ejecuta(&roto.join("sub"), &m.kb(), Some(m.dir.path()));
    assert!(
        !o.status.success(),
        "git roto bajo un .git debe ser exit != 0"
    );
    assert!(!String::from_utf8_lossy(&o.stdout).contains("sin_git"));
}

fn check(m: &Mundo, kb: &Path, json: bool) -> std::process::Output {
    let mut c = Command::new(bin());
    c.args(["rules", "--check", "--kb"]).arg(kb);
    if json {
        c.arg("--json");
    }
    c.env("GIT_CONFIG_GLOBAL", &m.cfg)
        .env("GIT_CONFIG_SYSTEM", &m.cfg)
        .output()
        .unwrap()
}

#[test]
fn check_limpio_sale_0() {
    let m = Mundo::nuevo();
    m.nota("projects/foo.md", &con_reglas("r", 10));
    m.nota("core/reglas-duras.md", &con_reglas("g", 3));
    let o = check(&m, &m.kb(), false);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty());
}

#[test]
fn check_exceso_sale_3() {
    let m = Mundo::nuevo();
    m.nota("projects/foo.md", &con_reglas("r", 11));
    let o = check(&m, &m.kb(), false);
    assert_eq!(o.status.code(), Some(3));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "exo rules --check: projects/foo.md tiene 11 reglas duras (máximo 10): desplaza la última\n"
    );
}

#[test]
fn check_cubre_subdirectorio_y_global() {
    let m = Mundo::nuevo();
    m.nota("projects/x/y.md", &con_reglas("r", 11));
    m.nota("core/reglas-duras.md", &con_reglas("g", 11));
    m.nota("projects/sin.md", "# sin sección\n");
    m.nota("projects/vacia.md", "## Reglas duras\n");
    let o = check(&m, &m.kb(), false);
    assert_eq!(o.status.code(), Some(3));
    let t = String::from_utf8_lossy(&o.stdout);
    assert!(t.contains("projects/x/y.md tiene 11"), "{t}");
    assert!(t.contains("core/reglas-duras.md tiene 11"), "{t}");
    assert_eq!(t.lines().count(), 2, "{t}");
}

#[test]
fn check_sin_git() {
    let m = Mundo::nuevo();
    // `.git` roto: si --check invocara git, saldría con error (exit 1).
    std::fs::write(m.dir.path().join("kb/.git"), "gitdir: /no/existe\n").unwrap();
    m.nota("projects/foo.md", &con_reglas("r", 3));
    assert_eq!(check(&m, &m.kb(), false).status.code(), Some(0));
    m.nota("projects/foo.md", &con_reglas("r", 11));
    assert_eq!(check(&m, &m.kb(), false).status.code(), Some(3));
}

#[test]
fn check_kb_sin_projects() {
    let m = Mundo::nuevo();
    let kb = m.dir.path().join("kb-minima");
    std::fs::create_dir_all(&kb).unwrap();
    let o = check(&m, &kb, false);
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stdout.is_empty());
}

#[test]
fn check_json_un_envelope_con_ruta_con_barra() {
    let m = Mundo::nuevo();
    m.nota("projects/x/y.md", &con_reglas("r", 12));
    let o = check(&m, &m.kb(), true);
    assert_eq!(o.status.code(), Some(3));
    let linea = String::from_utf8(o.stdout).unwrap();
    assert_eq!(linea.trim().lines().count(), 1);
    let v: Value = serde_json::from_str(linea.trim()).unwrap();
    assert_eq!(v["command"], "rules-check");
    assert_eq!(
        data(&v)["excesos"],
        serde_json::json!([{"nota": "projects/x/y.md", "reglas": 12}])
    );
}

fn coverage(m: &Mundo, json: bool) -> std::process::Output {
    let mut c = Command::new(bin());
    c.args(["rules", "--coverage", "--kb"]).arg(m.kb());
    if json {
        c.arg("--json");
    }
    c.env("GIT_CONFIG_GLOBAL", &m.cfg)
        .env("GIT_CONFIG_SYSTEM", &m.cfg)
        .output()
        .unwrap()
}

fn mundo_cobertura() -> Mundo {
    let m = Mundo::nuevo();
    m.nota("projects/ok.md", &con_reglas("r", 3));
    m.nota("projects/x/llena.md", &con_reglas("r", 10));
    m.nota("projects/sobra.md", &con_reglas("r", 11));
    m.nota("projects/sin.md", "# sin sección\n");
    m.nota("projects/vacia.md", "## Reglas duras\n");
    m.nota("core/reglas-duras.md", &con_reglas("g", 5));
    // `.git` roto: --coverage no invoca git.
    std::fs::write(m.dir.path().join("kb/.git"), "gitdir: /no/existe\n").unwrap();
    m
}

#[test]
fn coverage_json_estados_por_nota_y_sale_0_aunque_exceda() {
    let m = mundo_cobertura();
    let o = coverage(&m, true);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let linea = String::from_utf8(o.stdout).unwrap();
    assert_eq!(linea.trim().lines().count(), 1);
    let v: Value = serde_json::from_str(linea.trim()).unwrap();
    assert_eq!(v["command"], "rules-coverage");
    assert_eq!(
        data(&v),
        &serde_json::json!({"cap": 10,
            "totales": {"reglas": 29, "puntero": 0, "juicio": 0, "sin_check": 29},
            "notas": [
            {"nota": "core/reglas-duras.md", "reglas": 5, "estado": "ok", "puntero": 0, "juicio": 0, "sin_check": 5},
            {"nota": "projects/ok.md", "reglas": 3, "estado": "ok", "puntero": 0, "juicio": 0, "sin_check": 3},
            {"nota": "projects/sin.md", "reglas": 0, "estado": "sin_seccion", "puntero": 0, "juicio": 0, "sin_check": 0},
            {"nota": "projects/sobra.md", "reglas": 11, "estado": "excede", "puntero": 0, "juicio": 0, "sin_check": 11},
            {"nota": "projects/vacia.md", "reglas": 0, "estado": "seccion_vacia", "puntero": 0, "juicio": 0, "sin_check": 0},
            {"nota": "projects/x/llena.md", "reglas": 10, "estado": "al_cap", "puntero": 0, "juicio": 0, "sin_check": 10},
        ]})
    );
}

#[test]
fn coverage_texto_una_linea_por_nota_y_una_de_totales() {
    let m = mundo_cobertura();
    let o = coverage(&m, false);
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8_lossy(&o.stdout);
    assert_eq!(t.lines().count(), 7, "{t}");
    assert!(
        t.contains("al_cap\t10/10\tpuntero=0\tjuicio=0\tsin_check=10\tprojects/x/llena.md\n"),
        "{t}"
    );
    assert!(
        t.contains("sin_seccion\t0/10\tpuntero=0\tjuicio=0\tsin_check=0\tprojects/sin.md\n"),
        "{t}"
    );
    assert!(
        t.ends_with("total\t29\tpuntero=0\tjuicio=0\tsin_check=29\n"),
        "{t}"
    );
}

#[test]
fn coverage_marca_anexo_con_estado_propio_sin_tocar_el_resto() {
    let m = Mundo::nuevo();
    m.nota("projects/ok.md", &con_reglas("r", 3));
    m.nota(
        "projects/hechos.md",
        "---\nanexo: true\n---\n# hechos sin repo\n",
    );
    m.nota("projects/sin.md", "# sin sección\n");
    let o = coverage(&m, true);
    assert_eq!(o.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        data(&v)["notas"],
        serde_json::json!([
            {"nota": "projects/hechos.md", "reglas": 0, "estado": "anexo", "puntero": 0, "juicio": 0, "sin_check": 0},
            {"nota": "projects/ok.md", "reglas": 3, "estado": "ok", "puntero": 0, "juicio": 0, "sin_check": 3},
            {"nota": "projects/sin.md", "reglas": 0, "estado": "sin_seccion", "puntero": 0, "juicio": 0, "sin_check": 0},
        ])
    );
}

/// La nota global que siembra `exo init` (sección vacía) no inyecta ni falla.
#[test]
fn global_sembrada_vacia_es_lista_vacia() {
    let m = Mundo::nuevo();
    let semilla = exo::plantilla::FICHEROS
        .iter()
        .find(|(r, _)| *r == "core/reglas-duras.md")
        .unwrap()
        .1;
    m.nota(
        "core/reglas-duras.md",
        &exo::plantilla::render(semilla, "kb"),
    );
    m.nota("projects/foo.md", "## Reglas duras\n- a\n");
    let r = m.repo("foo");
    let v = m.rules(&r);
    assert_eq!(data(&v)["status"], "ok");
    assert_eq!(data(&v)["global"], serde_json::json!([]));
    assert_eq!(data(&v)["truncated"], 0);
}

#[test]
fn coverage_y_check_son_excluyentes() {
    let m = Mundo::nuevo();
    let o = Command::new(bin())
        .args(["rules", "--coverage", "--check", "--kb"])
        .arg(m.kb())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn las_sublineas_check_no_cuentan_para_el_cap_ni_van_a_ignoradas() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    let mut nota = String::from("## Reglas duras\n");
    for i in 1..=10 {
        nota.push_str(&format!("- r{i}\n  check: f\n"));
    }
    m.nota("projects/foo.md", &nota);
    let v = m.rules(&r);
    assert_eq!(data(&v)["rules"], lista("r", 10));
    assert_eq!(data(&v)["truncated"], 0);
    assert_eq!(data(&v)["ignored_lines"], serde_json::json!([]));
}

#[test]
fn check_repetido_vacio_u_huerfano_va_a_ignoradas_y_la_primera_gana() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/foo.md",
        "## Reglas duras\n  check: huerfano\n- a\n\tcheck: f\n  check: g\n- b\n  check:\n",
    );
    let v = m.rules(&r);
    assert_eq!(data(&v)["rules"], serde_json::json!(["a", "b"]));
    assert_eq!(
        data(&v)["ignored_lines"],
        serde_json::json!(["  check: huerfano", "  check: g", "  check:"])
    );
    assert_eq!(data(&v)["missing_checks"], serde_json::json!([]));
}

#[test]
fn coverage_clasifica_puntero_juicio_y_sin_check_por_nota_y_en_totales() {
    let m = Mundo::nuevo();
    m.nota(
        "projects/a.md",
        "## Reglas duras\n- p\n  check: scripts/x.sh\n- j\n  check: juicio\n- j2\n  check: juicio — gusto\n- s\n",
    );
    // 12 reglas con check: el recuento cubre también las que pasan del CAP.
    let mut b = String::from("## Reglas duras\n");
    for i in 1..=12 {
        b.push_str(&format!("- r{i}\n  check: engine/tests/t.rs::un_test\n"));
    }
    m.nota("projects/b.md", &b);
    let v: Value = serde_json::from_slice(&coverage(&m, true).stdout).unwrap();
    assert_eq!(
        data(&v)["totales"],
        serde_json::json!({"reglas": 16, "puntero": 13, "juicio": 2, "sin_check": 1})
    );
    assert_eq!(
        data(&v)["notas"][0],
        serde_json::json!({"nota": "projects/a.md", "reglas": 4, "estado": "ok",
            "puntero": 1, "juicio": 2, "sin_check": 1})
    );
    assert_eq!(data(&v)["notas"][1]["puntero"], 12);
}

fn rules_texto(m: &Mundo, cwd: &Path) -> std::process::Output {
    Command::new(bin())
        .args(["rules", "--kb"])
        .arg(m.kb())
        .arg("--cwd")
        .arg(cwd)
        .env("GIT_CONFIG_GLOBAL", &m.cfg)
        .env("GIT_CONFIG_SYSTEM", &m.cfg)
        .output()
        .unwrap()
}

#[test]
fn check_a_ruta_inexistente_avisa_sin_cambiar_el_exit_y_las_que_existen_no() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota(
        "projects/foo.md",
        "## Reglas duras\n- existe\n  check: f\n- sufijo\n  check: f::un_test\n- falta con flag\n  check: scripts/nada.sh --flag\n- juicio\n  check: juicio\n",
    );
    let sub = r.join("a/b");
    let v = m.rules(&sub);
    assert_eq!(
        data(&v)["missing_checks"],
        serde_json::json!([{"rule": "falta con flag", "check": "scripts/nada.sh"}])
    );
    let o = rules_texto(&m, &sub);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "exo rules: el check «scripts/nada.sh» de la regla «falta con flag» no existe en foo\n"
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ok foo: 4 reglas\n");
}

#[test]
fn check_con_todas_las_rutas_existentes_no_avisa() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    m.nota("projects/foo.md", "## Reglas duras\n- a\n  check: f\n");
    let o = rules_texto(&m, &r);
    assert_eq!(o.status.code(), Some(0));
    assert!(
        o.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(data(&m.rules(&r))["missing_checks"], serde_json::json!([]));
}

/// En texto, la regla de un check que falta se cita entera si es corta y con `…` si se corta.
#[test]
fn el_aviso_de_check_que_falta_marca_la_regla_recortada() {
    let m = Mundo::nuevo();
    let r = m.repo("foo");
    let larga = "x".repeat(61);
    m.nota(
        "projects/foo.md",
        &format!("## Reglas duras\n- corta\n  check: no/a.sh\n- {larga}\n  check: no/b.sh\n"),
    );
    let o = Command::new(bin())
        .args(["rules", "--kb"])
        .arg(m.kb())
        .arg("--cwd")
        .arg(&r)
        .output()
        .unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("«corta»"), "{err}");
    assert!(err.contains(&format!("«{}…»", "x".repeat(60))), "{err}");
}

#[test]
fn recall_mapa_no_se_combina_con_query_ni_con_content() {
    let m = Mundo::nuevo();
    m.nota("a.md", "---\ntitle: a\n---\nx\n");
    for extra in [&["--query", "x"][..], &["--content"]] {
        let o = Command::new(bin())
            .args(["recall", "--mapa", "--kb"])
            .arg(m.kb())
            .args(extra)
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("--mapa no se combina"),
            "{extra:?}"
        );
    }
}
