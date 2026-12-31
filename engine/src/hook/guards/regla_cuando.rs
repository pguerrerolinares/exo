//! Guard regla-cuando: entrega una regla dura con sublínea `cuando:` la primera vez que la
//! llamada casa con su disparador en esta sesión y agente. Una sola por llamada, y sola: en
//! compañía las reglas de proceso se diluyen (evals/techo-reglas-3b). En shell y agente deniega
//! una vez: el contexto de un `PreToolUse` llega junto al resultado de la llamada, tarde para un
//! commit o un push (enfoque B, descartado el 2026-10-25), y repetirla cuesta poco. No depende
//! de `uso.bloqueo`: escribir `cuando:` ya es decidir que esa llamada se interrumpe. Una edición
//! nunca se deniega: reemitirla es caro y la siguiente la corrige.

use super::estado_compartido::{ASIGNACION, ENVOLTORIOS, SEPARADORES, aplana};
use super::reglas::plazo_git;
use crate::hook::evento::{Clase, Decision, Entorno, Evento, Tool};
use crate::hook::journal;
use crate::hook::reflex::registra;
use crate::hook::shell_literal::{CITADO, sin_citas};
use crate::reglas::{self, Disparador};
use std::path::{Path, PathBuf};

/// Prefijo de los centinelas de entrega; `session_start` los borra tras compactar.
pub const CENTINELA: &str = "cuando-";

const DENY: &str = "Regla dura del dueño para esta llamada, entregada antes de ejecutarla:";
const DENY_FIN: &str = "Si tu llamada ya la cumple, repítela tal cual; si no, corrígela antes.";
const AVISO: &str = "Regla dura del dueño que aplica a esta llamada:";
const AVISO_FIN: &str = "Si lo que has lanzado no la cumple, corrígelo ahora.";

/// FNV-1a de 64 bits: estable entre versiones (el de `std` no lo promete) y sin dependencia.
fn hash(texto: &str) -> String {
    let h = texto.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}")
}

/// La ruta relativa a la raíz del repo que la contiene (el primer ancestro con `.git`), con `/`;
/// fuera de un repo, tal cual. Sin tocar disco más que para buscar ese `.git`: el fichero puede
/// no existir aún.
fn ruta_en_repo(ruta: &str, cwd: &Path) -> String {
    let abs: PathBuf = cwd.join(ruta);
    let rel = abs
        .ancestors()
        .skip(1)
        .find(|a| a.join(".git").symlink_metadata().is_ok())
        .and_then(|raiz| abs.strip_prefix(raiz).ok())
        .unwrap_or(&abs);
    rel.to_string_lossy().replace('\\', "/")
}

/// Palabras de control que `ENVOLTORIOS` no trae y tras las que viene un comando.
const CONTROL: &[&str] = &["if", "while", "until"];

/// Los comandos de la llamada tal como los ve una regex `shell`: partidos por separador, sin el
/// texto entre comillas que nadie ejecuta, sin asignaciones, envoltorios ni palabras de control
/// delante, y con los espacios colapsados. `^` es así el principio del comando. Una
/// continuación de línea no parte el comando; lo que ejecuta otro shell (`bash -c "…"`) y el
/// interior de cada `$(…)` son comandos más. Si las comillas no cierran se usa el comando
/// entero: ante la duda, se entrega de más.
fn comandos(cmd: &str, bash: bool) -> impl Iterator<Item = String> {
    let texto = bash
        .then(|| sin_citas(cmd))
        .flatten()
        // Lo que recibe otro shell entre comillas simples o por heredoc llega tal cual.
        .map(|t| t.replace("\\\n", " "))
        .unwrap_or_else(|| cmd.to_string());
    aplana(texto)
        .iter()
        .flat_map(|t| SEPARADORES.split(t))
        .map(|seg| {
            seg.split_whitespace()
                .filter(|t| !t.contains(CITADO))
                .skip_while(|t| {
                    ASIGNACION.is_match(t) || ENVOLTORIOS.contains(t) || CONTROL.contains(t)
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|c| !c.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
}

fn casa(d: &Disparador, tool: &Tool, cwd: &Path) -> bool {
    match (d, tool.clase) {
        (Disparador::Shell(re), Clase::Shell) => tool
            .command
            .as_deref()
            .is_some_and(|cmd| comandos(cmd, tool.nombre != "PowerShell").any(|c| re.is_match(&c))),
        (Disparador::Fichero(re), Clase::FileEdit) => tool
            .paths
            .iter()
            .any(|p| re.is_match(&ruta_en_repo(p, cwd))),
        (Disparador::Agente, Clase::Agent) => true,
        _ => false,
    }
}

pub fn regla_cuando(ev: &Evento, en: &Entorno) -> Decision {
    let Some(tool) = ev.tool.as_ref() else {
        return Decision::Allow;
    };
    let clase = match tool.clase {
        Clase::Shell => "shell",
        Clase::FileEdit => "fichero",
        Clase::Agent => "agente",
        _ => return Decision::Allow,
    };
    let Some(kb) = crate::hook::runner::kb_de(en) else {
        return Decision::Allow;
    };
    let cwd = crate::hook::runner::cwd_de(ev);
    // Un fallo al resolver ya lo enseña SessionStart (`error_engine`); aquí repetirlo en cada
    // llamada sería ruido.
    let Ok(salida) = reglas::resuelve_hasta(&kb, &cwd, plazo_git(en)) else {
        return Decision::Allow;
    };
    let agente: String = ev
        .agent_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let pendiente = salida.triggered.iter().find_map(|t| {
        let d = reglas::lee_disparador(&t.when).ok()?;
        let code = format!("{CENTINELA}{agente}-{}", hash(&t.rule));
        (casa(&d, tool, &cwd) && !journal::centinela_existe(en, ev.harness, &ev.session_id, &code))
            .then_some((t, code))
    });
    let Some((regla, code)) = pendiente else {
        return Decision::Allow;
    };
    // Sin centinela escrito un deny se repetiría en cada reintento: entonces solo avisa.
    let apuntado = !ev.session_id.is_empty() && {
        journal::escribe_centinela(en, ev.harness, &ev.session_id, &code);
        journal::centinela_existe(en, ev.harness, &ev.session_id, &code)
    };
    let deniega = apuntado && tool.clase != Clase::FileEdit;
    let modo = if deniega { "deny" } else { "steer" };
    registra(
        en,
        "regla-cuando",
        ev,
        &format!(
            "modo={modo} clase={clase} regla={}",
            &hash(&regla.rule)[..8]
        ),
    );
    if deniega {
        Decision::Deny(format!("{DENY}\n- {}\n{DENY_FIN}", regla.rule))
    } else {
        Decision::Steer(format!("{AVISO}\n- {}\n{AVISO_FIN}", regla.rule))
    }
}
