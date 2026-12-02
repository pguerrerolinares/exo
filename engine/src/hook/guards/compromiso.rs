//! Guard Compromiso (`UserPromptSubmit`): texto fijo que pide declarar `KB: <ruta>` o `KB: no`
//! antes de actuar. No busca ni carga índice ni embeddings (spec kb-uso-forzado §3.2).
use crate::hook::evento::{Decision, Entorno, Evento};
use crate::hook::reflex::registra;

/// Idéntico en cada turno para que cachee; ≤300 B.
pub const TEXTO: &str = "Antes de actuar, primera línea de tu respuesta: `KB: <ruta del mapa>` o `KB: no`. Si hay ruta, léela o lanza `exo search \"<consulta escrita por ti>\"` antes de tocar nada. La KB guarda decisiones previas que no están en este repo ni en tus pesos.";

/// Mensajes que no escribió el usuario: el harness los entrega como prompt.
const NO_USUARIO: [&str; 3] = [
    "<task-notification>",
    "<agent-message",
    "<side-sessions-event>",
];

fn motivo_omision(prompt: &str) -> Option<&'static str> {
    let p = prompt.trim_start();
    if p.is_empty() {
        Some("vacio")
    } else if p.starts_with('/') {
        Some("slash")
    } else if NO_USUARIO.iter().any(|t| p.starts_with(t)) {
        Some("no-usuario")
    } else {
        None
    }
}

/// Con `compromiso` apagado no registra nada: es el default y el log se llenaría
/// de una línea por prompt sin información (`kb-piezas` ya dice `compromiso=0`).
/// Nunca devuelve Deny/Block: en `UserPromptSubmit` borraría el prompt del usuario.
pub fn compromiso(ev: &Evento, en: &Entorno) -> Decision {
    let uso = en
        .seams
        .uso
        .unwrap_or_else(|| crate::config::uso_efectivo().0);
    if !uso.compromiso {
        return Decision::Allow;
    }
    if let Some(m) = motivo_omision(&ev.prompt) {
        registra(en, "kb-compromiso", ev, &format!("omitido={m}"));
        return Decision::Allow;
    }
    registra(en, "kb-compromiso", ev, "");
    Decision::Steer(TEXTO.into())
}
