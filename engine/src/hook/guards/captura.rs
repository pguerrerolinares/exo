//! Guards de captura automática: alimentan `crate::captura` desde los eventos del harness.
//! Todo es best-effort y ninguno espera al barrendero: el hijo se lanza desacoplado.

use super::index::lanza_desacoplado;
use crate::captura;
use crate::hook::evento::{Clase, Entorno, Evento, EventoKind};
use crate::hook::journal::{centinela_existe, escribe_centinela, registra_marca};
use crate::hook::reflex::registra;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

const MARCA_KB: &str = "kb-escrita";
const CENTINELA_CAPTURA: &str = "captura";

fn lanza_barrido(en: &Entorno, ev: &Evento) {
    let bin = match &en.seams.exo_bin {
        Some(b) => b.clone(),
        None => match std::env::current_exe() {
            Ok(b) => b,
            Err(e) => {
                registra(
                    en,
                    "captura-fallback",
                    ev,
                    &format!("reason=no-bin err={e}"),
                );
                return;
            }
        },
    };
    let log = en.state_dir.join("captura.log");
    let args = [OsStr::new("captura"), OsStr::new("barre")];
    if let Err(e) = lanza_desacoplado(&bin, &args, &log) {
        registra(
            en,
            "captura-fallback",
            ev,
            &format!("reason=detach-failed bin={} err={e}", bin.display()),
        );
    }
}

pub(crate) fn barre_si_hay(en: &Entorno, ev: &Evento) {
    if captura::hay_pendientes(en) {
        lanza_barrido(en, ev);
    }
}

/// `Stop`: deja el borrador de la sesión (solo del agente principal) y despierta al barrendero.
pub fn captura(ev: &Evento, en: &Entorno) {
    if ev.session_id.is_empty() || !ev.agent_id.is_empty() {
        return;
    }
    if let Err(e) = captura::anota_borrador(en, ev) {
        registra(
            en,
            "captura-fallback",
            ev,
            &format!("reason=borrador err={e}"),
        );
    }
    barre_si_hay(en, ev);
}

/// `SessionEnd`: cierra el borrador (elegible sin esperar a la ociosidad) y despierta al barrendero.
pub fn captura_cierre(ev: &Evento, en: &Entorno) {
    if ev.session_id.is_empty() {
        return;
    }
    if let Err(e) = captura::cierra_borrador(en, ev.harness, &ev.session_id) {
        registra(
            en,
            "captura-fallback",
            ev,
            &format!("reason=cierre err={e}"),
        );
    }
    barre_si_hay(en, ev);
}

/// `SessionStart`: centinela de que esta sesión tiene captura. El barrido de las que murieron
/// sin `SessionEnd` (`barre_si_hay`) lo lanza el runner aparte.
pub fn centinela_arranque(ev: &Evento, en: &Entorno) {
    if !ev.session_id.is_empty() && captura::ajustes(en).activa && captura::kb_de(en).is_some() {
        escribe_centinela(en, ev.harness, &ev.session_id, CENTINELA_CAPTURA);
    }
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p)
        .or_else(|_| {
            let nombre = p.file_name().unwrap_or_default();
            std::fs::canonicalize(p.parent().unwrap_or(p)).map(|d| d.join(nombre))
        })
        .unwrap_or_else(|_| p.to_path_buf())
}

fn bajo(dir: &Path, cwd: &Path, ruta: &str) -> bool {
    let p = Path::new(ruta);
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    };
    abs.starts_with(dir) || canon(&abs).starts_with(canon(dir))
}

/// `exo write new|append` al inicio de algún tramo del comando completo (el journal lo trunca a 200 B).
fn invoca_exo_write(cmd: &str) -> bool {
    cmd.split([';', '&', '|', '\n', '(', ')']).any(|tramo| {
        let mut t = tramo.split_whitespace();
        let bin = t.next().unwrap_or("").trim_matches(['"', '\'']);
        let base = bin.rsplit(['/', '\\']).next().unwrap_or(bin);
        matches!(base, "exo" | "exo.exe")
            && t.next() == Some("write")
            && matches!(t.next(), Some("new" | "append"))
    })
}

/// `PostToolUse`: una sesión que se documentó a mano (bitácora o `exo write`) no necesita apunte
/// automático. Editar otra nota de la KB no cuenta: retocar una regla no documenta la sesión, y
/// un apunte de más es más barato que una sesión perdida.
pub fn marca_kb(ev: &Evento, en: &Entorno) {
    if ev.kind != EventoKind::PostToolUse || ev.session_id.is_empty() {
        return;
    }
    let Some(tool) = &ev.tool else { return };
    let escribio = match tool.clase {
        Clase::FileEdit => captura::kb_de(en).is_some_and(|kb| {
            let cwd = crate::hook::runner::cwd_de(ev);
            let bitacoras = kb.join("log");
            tool.paths.iter().any(|p| bajo(&bitacoras, &cwd, p))
        }),
        Clase::Shell => tool.command.as_deref().is_some_and(invoca_exo_write),
        _ => false,
    };
    // Una marca por escritura, no por sesión: el barrendero la busca en cada tramo, y con una
    // sola el segundo tramo documentado a mano salía `auto` y duplicado. El centinela (lo lee
    // document-remind.sh) sí es uno por sesión.
    if escribio {
        let _ = registra_marca(en, ev, MARCA_KB);
        if !centinela_existe(en, ev.harness, &ev.session_id, MARCA_KB) {
            escribe_centinela(en, ev.harness, &ev.session_id, MARCA_KB);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::invoca_exo_write;

    #[test]
    fn detecta_exo_write_solo_new_y_append() {
        assert!(invoca_exo_write("exo write append --path x"));
        assert!(invoca_exo_write("cd /kb && /usr/bin/exo write new a"));
        assert!(invoca_exo_write("echo hi | \"exo\" write new a"));
        assert!(!invoca_exo_write("exo write replace a"));
        assert!(!invoca_exo_write("exo search write new"));
        assert!(!invoca_exo_write("echo exo write append"));
    }
}
