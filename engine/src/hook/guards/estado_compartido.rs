//! Guard estado-compartido (regla dura G2): pide confirmación antes de los subcomandos de git
//! que mutan o revierten estado que otra sesión puede estar usando — el stash (uno por repo,
//! compartido entre worktrees) y el árbol de trabajo (`checkout --`, `restore`, `reset --hard`,
//! `clean -f`). `Ask` y no `Deny`: a veces es justo lo que el usuario pidió.
//!
//! Heurística por segmento de shell, no un parser: `git` tiene que ir en posición de comando
//! (tras asignaciones `VAR=x` o `sudo`/`env`/`command`/`time`/`nohup`). Un separador dentro de
//! comillas parte el segmento igual: un `git stash` citado tras `;` en un mensaje pide
//! confirmación de más (cuesta un clic), y `echo "git stash"` no la pide.

use crate::hook::evento::{Clase, Decision, Entorno, Evento};
use crate::hook::reflex::registra;
use regex::Regex;
use std::sync::LazyLock;

const RAZON: &str = "Reflejo estado-compartido: este git muta estado que otra sesión puede estar usando (el stash es uno por repo y lo comparten todos los worktrees; `checkout --`, `restore`, `reset --hard` y `clean -f` pisan el árbol de trabajo). Para limpiar, comparar o falsar usa un worktree propio, `git diff`, `git show <rev>:<ruta>` o un commit WIP. Si es lo que el usuario pidió, confírmalo.";

static SEPARADORES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&&|\|\||[;|&\n()]").expect("regex válida"));
static ASIGNACION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").expect("regex válida"));
const ENVOLTORIOS: &[&str] = &["sudo", "env", "command", "time", "nohup", "exec"];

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
        i += if matches!(t[i].as_str(), "-C" | "-c") {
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
        "stash" => !matches!(a.first().map(String::as_str), Some("list" | "show")),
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
    let pide = SEPARADORES
        .split(cmd)
        .any(|seg| args_git(&tokens(seg)).is_some_and(muta));
    if !pide {
        return Decision::Allow;
    }
    registra(en, "estado-compartido-ask", ev, cmd);
    Decision::Ask(RAZON.into())
}
