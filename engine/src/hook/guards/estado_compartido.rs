//! Guard estado-compartido (regla dura G2): pide confirmación antes de los subcomandos de git
//! que mutan o revierten estado que otra sesión puede estar usando — el stash (uno por repo,
//! compartido entre worktrees) y el árbol de trabajo (`checkout --`, `restore`, `reset --hard`,
//! `clean -f`). `Ask` y no `Deny`: a veces es justo lo que el usuario pidió.
//!
//! Heurística por segmento de shell, no un parser: `git` tiene que ir en posición de comando
//! (tras asignaciones `VAR=x` o `sudo`/`env`/`command`/`time`/`nohup`). En Bash se descarta antes
//! el texto que no se ejecuta (`shell_literal`): comillas, comentarios y heredocs que solo citan
//! el comando no piden confirmación. En PowerShell, un separador entre comillas aún parte el
//! segmento y puede pedirla de más.

use crate::hook::evento::{Clase, Decision, Entorno, Evento};
use crate::hook::reflex::registra;
use crate::hook::shell_literal::{CITADO, sin_texto_literal};
use regex::Regex;
use std::sync::LazyLock;

const RAZON: &str = "reflejo estado-compartido. Este git muta estado que otra sesión puede estar usando (el stash es uno por repo y lo comparten todos los worktrees; `checkout --`, `restore`, `reset --hard` y `clean -f` pisan el árbol de trabajo). Para limpiar, comparar o falsar usa un worktree propio, `git diff`, `git show <rev>:<ruta>` o un commit WIP. Si es lo que el usuario pidió, confírmalo.";

pub(crate) static SEPARADORES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&&|\|\||[;|&\n()]").expect("regex válida"));
/// `$(…)` y `` `…` `` sin anidar (de dentro afuera): cada una se colapsa a un marcador, para
/// que `git -C "$(git rev-parse --show-toplevel)" stash` siga siendo un `git … stash`, y su
/// contenido se mira aparte como un comando más (`out=$(git stash)` también pide). Los
/// backticks se ejecutan también dentro de comillas dobles: no son un falso positivo.
pub(crate) static SUSTITUCION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$\([^()]*\)|`[^`]*`").expect("regex válida"));
pub(crate) const MARCADOR: &str = "\u{1}";
pub(crate) static ASIGNACION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").expect("regex válida"));
/// Lo que puede ir delante de `git` en posición de comando: envoltorios y palabras reservadas.
pub(crate) const ENVOLTORIOS: &[&str] = &[
    "sudo", "env", "command", "time", "nohup", "exec", "then", "do", "else", "elif", "!", "{",
];
/// Opciones globales de git que consumen el argumento siguiente.
const CON_ARGUMENTO: &[&str] = &["-C", "-c", "--git-dir", "--work-tree", "--namespace"];

fn tokens(seg: &str) -> Vec<String> {
    seg.split_whitespace()
        .map(|t| t.trim_matches(['"', '\'']).to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Argumentos tras `git` y sus opciones globales (`-C dir`, `-c k=v`, `--no-pager`, …).
fn args_git(t: &[String]) -> Option<&[String]> {
    let mut i = t
        .iter()
        .position(|x| !ASIGNACION.is_match(x) && !ENVOLTORIOS.contains(&x.as_str()))?;
    if t[i] != "git" && !t[i].ends_with("/git") && t[i] != "git.exe" {
        return None;
    }
    i += 1;
    while i < t.len() && t[i].starts_with('-') {
        i += if CON_ARGUMENTO.contains(&t[i].as_str()) {
            2
        } else {
            1
        };
    }
    t.get(i..)
}

fn tiene(a: &[String], largo: &str, corto: char) -> bool {
    a.iter().any(|x| {
        x == largo || (x.starts_with('-') && !x.starts_with("--") && x[1..].contains(corto))
    })
}

fn muta(args: &[String]) -> bool {
    let Some((sub, a)) = args.split_first() else {
        return false;
    };
    match sub.as_str() {
        // `create` solo escribe un commit suelto: ni la pila ni el árbol cambian.
        "stash" => !matches!(
            a.first().map(String::as_str),
            Some("list" | "show" | "create")
        ),
        "checkout" => a
            .iter()
            .any(|x| x == "--" || x == "." || x == "-f" || x == "--force"),
        "restore" => {
            let staged = tiene(a, "--staged", 'S');
            let worktree = tiene(a, "--worktree", 'W');
            !staged || worktree
        }
        "reset" => a.iter().any(|x| x == "--hard"),
        "clean" => tiene(a, "--force", 'f') && !tiene(a, "--dry-run", 'n'),
        _ => false,
    }
}

/// El comando con cada `$(…)` y `` `…` `` colapsada a `MARCADOR`, y antes el contenido de cada
/// una como un texto más.
pub(crate) fn aplana(mut plano: String) -> Vec<String> {
    let mut textos = vec![];
    loop {
        let mut dentro = vec![];
        let sig = SUSTITUCION
            .replace_all(&plano, |c: &regex::Captures| {
                let m = &c[0];
                let ini = if m.starts_with('$') { 2 } else { 1 };
                dentro.push(m[ini..m.len() - 1].to_string());
                MARCADOR
            })
            .into_owned();
        if dentro.is_empty() {
            break;
        }
        textos.extend(dentro);
        plano = sig;
    }
    textos.push(plano);
    textos
}

pub fn estado_compartido(ev: &Evento, en: &Entorno) -> Decision {
    if !ev.crudo.contains("git") {
        return Decision::Allow;
    }
    let Some(tool) = ev.tool.as_ref().filter(|t| t.clase == Clase::Shell) else {
        return Decision::Allow;
    };
    let Some(cmd) = tool.command.as_deref() else {
        return Decision::Allow;
    };
    let literal = (tool.nombre != "PowerShell")
        .then(|| sin_texto_literal(cmd))
        .flatten();
    let textos = aplana(literal.unwrap_or_else(|| cmd.to_string()));
    let Some(seg) = textos
        .iter()
        .flat_map(|t| SEPARADORES.split(t))
        .find(|seg| args_git(&tokens(seg)).is_some_and(muta))
        .map(|s| s.trim().replace(MARCADOR, "$(…)").replace(CITADO, "…"))
    else {
        return Decision::Allow;
    };
    registra(en, "estado-compartido-ask", ev, cmd);
    Decision::Ask(format!("`{seg}`: {RAZON}"))
}
