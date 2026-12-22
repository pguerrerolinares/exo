//! Directorios en los que un comando de shell crea commits. El journal corta el comando a
//! 200 B, así que esto se calcula al anotarlo, con el comando entero (#310).
//!
//! Heurística por segmento, no un intérprete: sigue `cd`, `git -C`, subshells y las
//! asignaciones literales del propio comando (`W=/repo; git -C $W commit`). Lo que no puede
//! resolver (`$(…)`, variables del entorno, bucles, rutas con espacios) no se apunta: quien lee
//! el journal decide con `git log`, y un directorio adivinado le daría commits de otra sesión.

use super::guards::estado_compartido::{ASIGNACION, ENVOLTORIOS, MARCADOR, SUSTITUCION};
use super::shell_literal::sin_texto_literal;
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

/// Un `git -C otro log` no cuenta: solo mira.
const CREAN_COMMIT: &[&str] = &["commit", "cherry-pick", "revert", "am", "rebase"];
const CON_ARGUMENTO: &[&str] = &["-c", "--work-tree", "--namespace"];
const DIRS_MAX: usize = 8;
/// Más anidamiento que esto no es un comando real, y cada nivel cuesta otra pasada.
const ANIDADO_MAX: usize = 16;
/// Techo de un valor: `a=$a$a` repetido crece en potencias de dos.
const VALOR_MAX: usize = 4096;

static SEPARADOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[;|&\n()]").expect("regex válida"));
/// `$W`, `${W}` y sus formas entre comillas dobles, donde `sin_texto_literal` deja el marcador
/// de citado (`\u{2}`) en lugar del `$` y las llaves.
static VARIABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[$\x02]([A-Za-z_][A-Za-z0-9_]*)|\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\x02[{\x02]([A-Za-z_][A-Za-z0-9_]*)[}\x02]")
        .expect("regex válida")
});

type Vars = HashMap<String, String>;

/// El valor de una palabra, o `None` si lleva algo que solo el shell sabe.
fn resuelve(palabra: &str, vars: &Vars, ps: bool) -> Option<String> {
    // Una comilla suelta es media palabra: la ruta llevaba un espacio.
    let mut ok = ['"', '\'']
        .iter()
        .all(|q| palabra.matches(*q).count() % 2 == 0);
    let v = VARIABLE.replace_all(palabra, |c: &Captures| {
        let nombre = c.iter().skip(1).flatten().next().map_or("", |m| m.as_str());
        vars.get(nombre).cloned().unwrap_or_else(|| {
            ok = false;
            String::new()
        })
    });
    let v = match v.strip_prefix('~') {
        Some(r) if r.is_empty() || r.starts_with('/') => format!("{}{r}", vars.get("HOME")?),
        // `~otro`: la casa de otro usuario.
        Some(_) => return None,
        None => v.replace(['"', '\''], ""),
    };
    let raro = |c: char| c.is_control() || "$`*?".contains(c) || (c == '\\' && !ps);
    (ok && v.len() <= VALOR_MAX && !v.contains(raro)).then_some(v)
}

fn absoluta(p: &str) -> bool {
    p.starts_with(['/', '\\']) || p.chars().nth(1) == Some(':')
}

/// `dir` tras ir a `p`; `None` si no se sabía dónde estaba y `p` es relativa.
fn cambia(dir: Option<String>, p: &str) -> Option<String> {
    let nuevo = match dir {
        Some(b) if !b.is_empty() && !absoluta(p) => format!("{b}/{p}"),
        None if !absoluta(p) => return None,
        _ => p.to_string(),
    };
    // Sin techo, `cd a;` repetido miles de veces cuesta segundos dentro del hook.
    (nuevo.len() <= VALOR_MAX).then_some(nuevo)
}

/// Directorios (absolutos, o relativos al cwd del evento; `""` es ese cwd) donde `cmd` corre un
/// git que crea commits, sin repetir. `ps`: PowerShell, sin variables ni comillas analizadas.
///
/// `cwd` es el del evento, que `PostToolUse` manda ya cambiado por los `cd` del comando o sin
/// cambiar (medido: 129 y 78 veces): ver `sin_repetir_cd`.
pub fn dirs_de_commit(cmd: &str, cwd: &Path, home: &Path, ps: bool) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    if !cmd.contains("git") {
        return dirs;
    }
    let plano = if ps {
        Some(cmd.to_string())
    } else {
        sin_texto_literal(&cmd.replace("\\\n", " "))
    };
    let Some(mut plano) = plano else {
        return dirs;
    };
    for _ in 0..ANIDADO_MAX {
        if !SUSTITUCION.is_match(&plano) {
            break;
        }
        plano = SUSTITUCION.replace_all(&plano, MARCADOR).into_owned();
    }

    let mut vars = Vars::from([("HOME".to_string(), home.display().to_string())]);
    let mut dir = Some(String::new());
    let mut pila = Vec::new();
    let mut ini = 0;
    let cortes = SEPARADOR.find_iter(&plano).map(|m| (m.start(), m.as_str()));
    for (fin, sep) in cortes.chain([(plano.len(), "")]) {
        let seg = &plano[ini..fin];
        ini = fin + sep.len();
        let fuera = pila.is_empty().then_some(cwd);
        if let Some(d) = segmento(seg, &mut vars, &mut dir, fuera, ps)
            && dirs.len() < DIRS_MAX
            && !dirs.contains(&d)
        {
            dirs.push(d);
        }
        match sep {
            "(" if pila.len() == ANIDADO_MAX => return dirs,
            "(" => {
                pila.push((dir.clone(), vars.clone()));
                // El subshell hereda los `cd` de fuera; los suyos ya no cambian el cwd.
                if fuera.is_some() {
                    dir = dir.map(|d| sin_repetir_cd(d, cwd));
                }
            }
            ")" => {
                if let Some(antes) = pila.pop() {
                    (dir, vars) = antes;
                }
            }
            _ => {}
        }
    }
    dirs
}

/// `dir` tras los `cd` relativos del comando, visto desde el cwd del evento: `""` si ese cwd ya
/// termina en él (los `cd` ya están aplicados) o si solo sube (`..` no deja rastro en el cwd, y
/// aplicarlo dos veces acabaría en el repo de fuera).
fn sin_repetir_cd(dir: String, cwd: &Path) -> String {
    let nombrado: PathBuf = Path::new(&dir)
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .collect();
    // `ends_with` de una ruta vacía es cierto.
    if !absoluta(&dir) && cwd.ends_with(nombrado) {
        String::new()
    } else {
        dir
    }
}

/// Aplica un comando simple al estado; `Some(dir)` si es un git que crea commits en `dir`.
/// `cwd`: el del evento, o `None` dentro de un subshell, cuyos `cd` nunca lo cambian.
fn segmento(
    seg: &str,
    vars: &mut Vars,
    dir: &mut Option<String>,
    cwd: Option<&Path>,
    ps: bool,
) -> Option<String> {
    let t: Vec<&str> = seg.split_whitespace().collect();
    let asigna = |vars: &mut Vars, ps_: &[&str]| {
        for (n, v) in ps_.iter().filter_map(|p| p.split_once('=')) {
            match resuelve(v, vars, ps) {
                Some(v) => vars.insert(n.to_string(), v),
                None => vars.remove(n),
            };
        }
    };
    let Some(i) = t.iter().position(|x| {
        !ASIGNACION.is_match(x) && !ENVOLTORIOS.contains(x) && !["if", "while", "until"].contains(x)
    }) else {
        asigna(vars, &t);
        return None;
    };
    let args = &t[i + 1..];
    match t[i].trim_matches(['"', '\'']) {
        "export" => asigna(vars, args),
        "for" | "read" => vars.retain(|n, _| !args.contains(&n.as_str())),
        "cd" | "pushd" | "Set-Location" => {
            let destino = args.iter().find(|a| **a == "-" || !a.starts_with('-'));
            *dir = match destino {
                None => vars.get("HOME").cloned(),
                Some(&"-") => None,
                Some(a) => resuelve(a, vars, ps).and_then(|d| cambia(dir.take(), &d)),
            };
        }
        "popd" => *dir = None,
        g if g == "git" || g.ends_with("/git") || g == "git.exe" => {
            let mut d = match cwd {
                Some(cwd) => dir.clone().map(|d| sin_repetir_cd(d, cwd)),
                None => dir.clone(),
            };
            let mut args = args.iter();
            while let Some(a) = args.next() {
                match *a {
                    "-C" => {
                        let r = resuelve(args.next()?, vars, ps)?;
                        d = cambia(d, &r);
                    }
                    // El commit va a otro sitio que el directorio.
                    a if a.starts_with("--git-dir") => return None,
                    a if CON_ARGUMENTO.contains(&a) => {
                        args.next();
                    }
                    a if a.starts_with('-') => {}
                    a => return d.filter(|_| CREAN_COMMIT.contains(&a)),
                }
            }
        }
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::dirs_de_commit;
    use std::path::Path;

    fn bash(cmd: &str) -> Vec<String> {
        dirs_de_commit(cmd, Path::new("/repos/a"), Path::new("/home/ana"), false)
    }

    #[test]
    fn directorios_de_un_commit_en_bash() {
        for (cmd, dirs) in [
            ("git commit -m x", &[""][..]),
            ("git -C /otro commit -m x", &["/otro"]),
            (
                "git -C /otro -C sub -c a.b=c --no-pager commit",
                &["/otro/sub"],
            ),
            (
                "cd /otro && git add . && git commit -m 'a; cd /no'",
                &["/otro"],
            ),
            ("cd sub; git commit", &["sub"]),
            ("cd ../b/ && git commit", &["../b/"]),
            // El cwd del evento, /repos/a, ya es el de después.
            ("cd ../a; git commit", &[""]),
            ("cd a && git -C x commit", &["x"]),
            ("cd .. && git -C x commit", &["x"]),
            ("(cd sub && git commit)", &["sub"]),
            ("cd .. && (git add . && git commit)", &[""]),
            ("cd ../a && (cd x && git commit); git commit", &["x", ""]),
            ("cd /a && cd b && git commit", &["/a/b"]),
            // Los cuatro casos reales medidos en #310 son de esta forma.
            (
                "W=/otro\ngit -C $W add .\ngit -C \"$W\" commit -q -F -",
                &["/otro"],
            ),
            ("export W=/otro R=r; git -C ${W}/$R commit", &["/otro/r"]),
            ("W=/a git -C /otro commit", &["/otro"]),
            ("cd ~/r && git commit", &["/home/ana/r"]),
            ("cd && git commit", &["/home/ana"]),
            (
                "cd '/otro' && git commit -m \"$(cat <<'E'\nfix: a (b); cd /no\nE\n)\"",
                &["/otro"],
            ),
            ("cd /a; cd /b; git commit", &["/b"]),
            ("cd $X; cd /otro; git commit", &["/otro"]),
            ("/usr/bin/git -C /otro commit", &["/otro"]),
            ("git.exe -C /otro commit", &["/otro"]),
            ("git -c user.name=$(whoami) commit", &[""]),
            ("(cd /sub && git commit); git commit", &["/sub", ""]),
            ("if git -C /otro commit; then echo; fi", &["/otro"]),
            (
                "cd /otro 2>/dev/null && git commit >/dev/null 2>&1",
                &["/otro"],
            ),
            ("cd /otro &>/dev/null; git commit", &["/otro"]),
            (
                "git -C /a commit; git -C /a commit; git -C /b revert x",
                &["/a", "/b"],
            ),
            (
                "cat > m <<'E'\ncd /no\ngit -C /no commit\nE\ngit commit -F m",
                &[""],
            ),
            (
                "cat <<-E\n\tgit -C /no commit\n\tE\ngit -C /si am p",
                &["/si"],
            ),
            ("# git -C /no commit\ngit -C /si commit", &["/si"]),
            ("git -C /otro \\\n  commit -m x", &["/otro"]),
            ("W=$(pwd); cd /otro; git commit -m \"$(cat a)\"", &["/otro"]),
        ] {
            assert_eq!(bash(cmd), dirs, "{cmd}");
        }
    }

    #[test]
    fn lo_que_no_crea_commits_o_no_se_puede_resolver_no_se_apunta() {
        for cmd in [
            "",
            "ls",
            "git -C /otro log --grep commit",
            "git -C /otro status && echo git commit",
            "echo 'git -C /otro commit'",
            "git -C $W commit",
            "git -C $(git rev-parse --show-toplevel) commit",
            "git -C `pwd` commit",
            "W=$(mktemp -d); git -C $W commit",
            "W=/a; for W in /b /c; do git -C $W commit; done",
            "cd '/con espacio' && git commit",
            "cd /con\\ espacio && git commit",
            "cd - && git commit",
            "cd $X && git commit",
            "git --git-dir=/otro/.git commit",
            "git -C",
            "cd ~otro && git commit",
            "pushd /a; popd; git commit",
            "docker commit c img-git",
        ] {
            assert_eq!(bash(cmd), Vec::<String>::new(), "{cmd}");
        }
    }

    #[test]
    fn en_powershell_la_barra_invertida_es_de_la_ruta() {
        let ps = |c: &str| dirs_de_commit(c, Path::new("C:\\x"), Path::new("C:\\u"), true);
        assert_eq!(ps("Set-Location C:\\r; git commit"), ["C:\\r"]);
        assert_eq!(ps("git -C \"C:\\repo\" commit"), ["C:\\repo"]);
        assert_eq!(ps("git -C $w commit"), Vec::<String>::new());
    }

    /// El hook lo llama con cualquier comando: ni pánico, ni valores que crezcan sin techo.
    #[test]
    fn comandos_rotos_o_enormes_no_rompen() {
        for cmd in [
            "git -C \"/sin cerrar commit",
            "git 'commit",
            "git $",
            "git ${",
            "git $(",
            "git `",
            "git \\",
            "git <<",
            "git <<E\ncommit",
            "git )))((( commit",
            "git <(a) >(b) commit 🦀 ñ",
            "#git",
        ] {
            bash(cmd);
        }
        let dobla = format!("a=xxxxxxxx{}; git -C $a commit", "; a=$a$a".repeat(60));
        assert_eq!(bash(&dobla), Vec::<String>::new());
        assert_eq!(
            bash(&format!("git -C /{} commit", "x".repeat(1 << 20))),
            Vec::<String>::new()
        );
        for n in [20, 20_000] {
            let hondo = format!("{}git -C /x commit{}", "(".repeat(n), ")".repeat(n));
            assert_eq!(bash(&hondo), Vec::<String>::new());
            bash(&format!("git {}{}", "$(".repeat(n), ")".repeat(n)));
        }
        let largo = format!("git -C /a{} commit", " -C a".repeat(10_000));
        assert_eq!(bash(&largo), Vec::<String>::new());
        let muchos: String = (0..50).map(|i| format!("git -C /r{i} commit;")).collect();
        assert_eq!(bash(&muchos).len(), 8);
    }
}
