//! Guard search-first: bloquea una vez por sesión (o avisa, con `uso.bloqueo=false`)
//! si el primer trabajo sustantivo llega sin consulta previa a la KB en el journal.
use crate::hook::evento::{Decision, Entorno, Evento};
use crate::hook::journal::Registro;
use crate::hook::matriz::Guard;
use crate::hook::{journal, reflex};
use crate::rutas;
use regex::Regex;
use std::path::PathBuf;
use std::sync::OnceLock;

const AVISO: &str = "Reflejo search-first: aún no has consultado la KB en esta sesión. Mira el `Mapa de la KB` y lanza `exo search \"<tema>\"` o abre la nota por su ruta. Si de verdad no aplica, dilo en una línea y sigue.";
const DENY: &str = "Bloqueado una vez: aún no has consultado la KB en esta sesión. Mira el `Mapa de la KB` y lanza `exo search \"<tema>\"` o abre la nota por su ruta. Si de verdad no aplica, dilo en una línea y repite la acción: pasará.";
const CODE: &str = "search-first";
const CODE_DENY: &str = "search-first-deny";

/// Fuente de verdad del patrón de consulta; `scripts/kb-uso.py` (`BUSQUEDA_PATRON`) lo copia
/// y el test `search_first_patron_igual_al_de_kb_uso_py` falla si divergen.
pub const BUSQUEDA_PATRON: &str =
    r"(^|[;&|/\s])exo(\.exe)?\s+(search|targets|recall\s[^;&|]*--query)(\s|=|$)";

fn busqueda() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(BUSQUEDA_PATRON).expect("regex literal"))
}

/// Forma de consulta que registra el journal, si `r` es una.
fn via(r: &Registro, kb: Option<&str>, cwd: &str) -> Option<&'static str> {
    if r.kind != "tool" {
        return None;
    }
    match r.tool.as_str() {
        "Bash" if busqueda().is_match(&r.cmd) => Some("bash"),
        "PowerShell" if busqueda().is_match(&r.cmd) => Some("powershell"),
        "Read" if kb.is_some_and(|k| r.paths.iter().any(|p| rutas::bajo(k, p, cwd))) => {
            Some("read")
        }
        _ => None,
    }
}

fn raiz_kb(en: &Entorno) -> Option<PathBuf> {
    en.seams
        .exo_kb
        .clone()
        .or_else(|| crate::kb_desde_config().ok())
}

pub fn search_first(ev: &Evento, en: &Entorno) -> Decision {
    // Por nombre y no por Clase: `Edit` sin ruta se clasifica Other y debe avisar.
    let tools = Guard::SearchFirst.tools(ev.harness);
    let aplica = ev
        .tool
        .as_ref()
        .is_some_and(|t| tools.contains(&t.nombre.as_str()));
    if !aplica || !ev.agent_id.is_empty() {
        return Decision::Allow;
    }

    if journal::centinela_existe(en, ev.harness, &ev.session_id, CODE) {
        return Decision::Allow;
    }
    let lectura = journal::lee(en, ev.harness, &ev.session_id, "");
    if let Ok(Some(l)) = &lectura
        && l.registros
            .iter()
            .any(|r| r.kind == "warn" && r.code == CODE)
    {
        return Decision::Allow;
    }
    // Antes de decidir: como mucho un intento por sesión, haya veredicto o no.
    let escrito = journal::registra_warn(en, ev, CODE).is_ok();
    if escrito {
        journal::escribe_centinela(en, ev.harness, &ev.session_id, CODE);
    }

    let motivo = match &lectura {
        Err(_) => Some("motivo=journal-ilegible"),
        Ok(None) if !escrito => Some("motivo=journal-no-escribible"),
        Ok(None) => None,
        Ok(Some(l)) => {
            let kb = raiz_kb(en);
            let kb = kb.as_ref().map(|k| k.to_string_lossy());
            if let Some(v) = l
                .registros
                .iter()
                .find_map(|r| via(r, kb.as_deref(), &ev.cwd))
            {
                reflex::registra(en, "search-first-ok", ev, &format!("via={v}"));
                return Decision::Allow;
            }
            (!escrito).then_some("motivo=journal-no-escribible")
        }
    };
    // Sin warn registrado la 2ª llamada volvería a denegar: en bucle. Se degrada a aviso.
    if en
        .seams
        .uso
        .unwrap_or_else(|| crate::config::uso_efectivo().0)
        .bloqueo
        && motivo.is_none()
    {
        reflex::registra(en, CODE_DENY, ev, "");
        return Decision::Deny(DENY.into());
    }
    reflex::registra(en, CODE, ev, motivo.unwrap_or(""));
    Decision::Steer(AVISO.into())
}
