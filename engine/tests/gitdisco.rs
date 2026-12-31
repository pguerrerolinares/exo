//! Paridad del lector sin procesos (`exo::gitdisco`) con el git real.

use exo::captura::repo_de;
use exo::gitdisco::{Arbol, Lectura, hay_ref, lee};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const PLAZO: Duration = Duration::from_secs(30);

fn sale(dir: &Path, args: &[&str]) -> (bool, String) {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@exo.local", "-c", "user.name=exo-test"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&o.stdout);
    (
        o.status.success(),
        s.trim_end_matches(['\n', '\r']).to_string(),
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let (ok, s) = sale(dir, args);
    assert!(ok, "git {args:?} en {}", dir.display());
    s
}

fn repo(raiz: &Path, nombre: &str) -> PathBuf {
    let r = raiz.join(nombre);
    std::fs::create_dir_all(&r).unwrap();
    git(&r, &["init", "-q"]);
    git(&r, &["commit", "-q", "--allow-empty", "-m", "inicio"]);
    r
}

fn anade(fichero: &Path, texto: &str) {
    let mut t = std::fs::read_to_string(fichero).unwrap();
    t.push_str(texto);
    std::fs::write(fichero, t).unwrap();
}

/// El lector se pronuncia y dice lo mismo que git.
fn igual_que_git(cwd: &Path) -> Arbol {
    let Some(Lectura::Dentro(a)) = lee(cwd) else {
        panic!("el lector no se pronuncia en {}", cwd.display());
    };
    let toplevel = git(cwd, &["rev-parse", "--show-toplevel"]);
    // Como texto, no como `Path`: el formato de Windows (barras, mayúsculas) también cuenta.
    #[cfg(windows)]
    assert_eq!(a.raiz.to_str().unwrap(), toplevel);
    assert_eq!(a.raiz, PathBuf::from(&toplevel));
    let comun = git(
        cwd,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    assert_eq!(
        std::fs::canonicalize(&a.comun).unwrap(),
        std::fs::canonicalize(comun).unwrap()
    );
    let (hay, url) = sale(cwd, &["config", "--get", "remote.origin.url"]);
    assert_eq!(a.url, hay.then_some(url), "{}", cwd.display());
    a
}

#[test]
fn checkout_subdirectorio_y_worktree() {
    let d = tempfile::tempdir().unwrap();
    let r = repo(d.path(), "proyecto");
    std::fs::create_dir_all(r.join("src/a")).unwrap();
    assert_eq!(igual_que_git(&r).url, None, "sin remoto");
    igual_que_git(&r.join("src/a"));
    assert_eq!(repo_de(&r.join("src/a"), PLAZO).nombre, "proyecto");

    let wt = d.path().join("wt");
    git(&r, &["worktree", "add", "-q", wt.to_str().unwrap()]);
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    igual_que_git(&wt.join("sub"));
    assert_eq!(repo_de(&wt, PLAZO).nombre, "proyecto");
}

#[test]
fn gitdir_relativo() {
    let d = tempfile::tempdir().unwrap();
    let r = repo(d.path(), "separado");
    std::fs::rename(r.join(".git"), d.path().join("aparte.git")).unwrap();
    std::fs::write(r.join(".git"), "gitdir: ../aparte.git\n").unwrap();
    igual_que_git(&r);
}

/// Un submódulo lleva `core.worktree`: no lo decide el lector, y `repo_de` da lo de git.
#[test]
fn submodulo_cae_a_git() {
    let d = tempfile::tempdir().unwrap();
    let dep = repo(d.path(), "dep");
    let r = repo(d.path(), "padre");
    // Con `/`: el nombre sale del último componente de la url.
    let url = dep.to_str().unwrap().replace('\\', "/");
    git(&r, &["submodule", "add", "-q", &url, "lib"]);
    let sub = r.join("lib");
    assert_eq!(lee(&sub), None);
    let visto = repo_de(&sub, PLAZO);
    assert_eq!(visto.nombre, "dep");
    assert_eq!(
        visto.raiz,
        PathBuf::from(git(&sub, &["rev-parse", "--show-toplevel"]))
    );
}

#[test]
fn url_como_config_get() {
    let d = tempfile::tempdir().unwrap();
    for (i, cuerpo) in [
        "\turl = git@example.com:equipo/uno.git\n",
        "\turl = a\n\turl = https://example.com/equipo/la-ultima.git/\n",
        "\turl = \"C:\\\\repos\\\\con # almohadilla\"  # comentario\n",
        "\turl = /ruta/con  dos espacios ; comentario\n",
        "\tURL = \"entre \\\"comillas\\\"\"x\"  \" \n",
        "\turl =\n",
    ]
    .iter()
    .enumerate()
    {
        let r = repo(d.path(), &format!("r{i}"));
        anade(
            &r.join(".git/config"),
            &format!("# nota\n[Remote \"origin\"]\n{cuerpo}[branch \"a/b\"]\n\tremote = origin\n"),
        );
        igual_que_git(&r);
    }
}

#[test]
fn lo_que_no_entiende_se_lo_deja_a_git() {
    let d = tempfile::tempdir().unwrap();
    for (i, extra) in [
        "[include]\n\tpath = otro\n",
        "[includeIf \"gitdir:x/\"]\n\tpath = otro\n",
        "[extensions]\n\tworktreeConfig = true\n",
        "[core]\n\tworktree = ..\n",
        "[core]\n\tbare = true\n",
        "[remote.origin]\n\turl = x\n",
        "[remote \"origin\"] url = x\n",
        "[remote \"origin\"]\n\turl = a\\\n b\n",
    ]
    .iter()
    .enumerate()
    {
        let r = repo(d.path(), &format!("r{i}"));
        anade(&r.join(".git/config"), extra);
        assert_eq!(lee(&r), None, "{extra}");
    }
    let r = repo(d.path(), "dentro");
    assert_eq!(lee(&r.join(".git/refs")), None, "dentro del .git");
    git(d.path(), &["init", "-q", "--bare", "bare.git"]);
    assert_eq!(lee(&d.path().join("bare.git")), None);
    assert_eq!(lee(&d.path().join("no-existe")), None);
    // `.git` roto, como directorio y como fichero.
    let roto = d.path().join("roto");
    std::fs::create_dir_all(roto.join(".git")).unwrap();
    assert_eq!(lee(&roto), None);
    let roto = d.path().join("roto2");
    std::fs::create_dir_all(&roto).unwrap();
    std::fs::write(roto.join(".git"), "gitdir: ../no-esta\n").unwrap();
    assert_eq!(lee(&roto), None);
}

#[test]
fn fuera_de_un_repo() {
    let d = tempfile::tempdir().unwrap();
    let fuera = d.path().join("suelto");
    std::fs::create_dir_all(&fuera).unwrap();
    assert_eq!(lee(&fuera), Some(Lectura::Fuera));
    let r = repo_de(&fuera, PLAZO);
    assert_eq!((r.nombre.as_str(), r.raiz), ("suelto", fuera));
}

#[test]
fn ref_suelta_y_empaquetada() {
    const TAG: &str = "refs/tags/distill/last";
    let d = tempfile::tempdir().unwrap();
    let r = repo(d.path(), "kb");
    let comun = igual_que_git(&r).comun;
    assert_eq!(hay_ref(&comun, TAG), Some(false));
    git(&r, &["tag", "distill/last"]);
    assert_eq!(hay_ref(&comun, TAG), Some(true), "suelta");
    git(&r, &["pack-refs", "--all", "--prune"]);
    assert!(!comun.join(TAG).exists());
    assert_eq!(hay_ref(&comun, TAG), Some(true), "empaquetada");
    assert_eq!(hay_ref(&comun, "refs/tags/distill/otra"), Some(false));
    std::fs::create_dir_all(comun.join("refs/tags/distill")).unwrap();
    std::fs::write(comun.join(TAG), "ref: refs/heads/no\n").unwrap();
    assert_eq!(hay_ref(&comun, TAG), None, "simbólica");
}
