//! Guard secretos (regla dura G1): que una clave no entre en un comando ni en un fichero.
//! Reusa el detector del gate de `exo write` (`crate::secretos`, #281): mismos patrones y la
//! misma marca de escape (`exo:allow-secret` en la línea).
//!
//! Deniega solo las reglas de forma inequívoca (`secretos::es_prefijo`: prefijos de GitHub,
//! GitLab, Slack, AWS, `sk-` y PEM con cuerpo). El resto del nivel A (URL con credenciales,
//! Bearer/JWT, tarjeta) y el nivel B solo se registran (`secretos-b`): casan también con la
//! práctica recomendada (`https://u:$TOKEN@…`, `Bearer TU_API_KEY`) y con números que pasan
//! Luhn por azar. Las líneas que la marca silenció se registran (`secretos-permitida`): la marca
//! la escribe el propio agente. Ni la razón ni el log llevan el valor.
//!
//! También deniega los comandos que imprimen el entorno entero (`entorno_volcado`): `Deny` y no
//! `Ask` porque una sesión desatendida se quedaría parada esperando la confirmación.

use super::entorno_volcado::volcado;
use crate::hook::evento::{Clase, Decision, Entorno, Evento};
use crate::hook::reflex::registra;
use crate::secretos::{Hallazgo, MARCA_PERMITE, es_prefijo, escanea};
use serde_json::Value;

/// Campos del `tool_input` cuyo texto acaba en un comando o en un fichero, por tool. Lo que se
/// reemplaza (`old_string`) no se escanea: ya está ahí.
fn campos(tool: &str) -> &'static [&'static str] {
    match tool {
        "Bash" | "PowerShell" | "apply_patch" => &["command"],
        "Write" => &["content"],
        "Edit" => &["new_string"],
        "NotebookEdit" => &["new_source"],
        _ => &[],
    }
}

fn texto(tool: &str, input: &Value) -> String {
    let crudo: Vec<&str> = campos(tool)
        .iter()
        .filter_map(|k| input.get(*k).and_then(Value::as_str))
        .collect();
    let crudo = crudo.join("\n");
    if tool != "apply_patch" {
        return crudo;
    }
    // Del patch solo cuenta lo que se añade: borrar un secreto filtrado tiene que poder pasar.
    crudo
        .lines()
        .filter_map(|l| l.strip_prefix('+'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn resume(hs: &[&Hallazgo]) -> String {
    hs.iter()
        .map(|h| format!("{} (línea {}, {})", h.regla, h.linea, h.muestra))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn secretos(ev: &Evento, en: &Entorno) -> Decision {
    let Some(tool) = ev.tool.as_ref() else {
        return Decision::Allow;
    };
    let t = texto(&tool.nombre, &tool.input);
    if t.is_empty() {
        return Decision::Allow;
    }
    if tool.clase == Clase::Shell
        && let Some(que) = volcado(&t, tool.nombre == "PowerShell")
    {
        if !t.contains(MARCA_PERMITE) {
            registra(en, "secretos-entorno-deny", ev, que);
            return Decision::Deny(format!(
                "Reflejo secretos: este comando imprime el entorno entero (`{que}`), con las claves, y la salida se queda en el transcript. Una variable: `printenv NOMBRE`. Solo los nombres: `env | cut -s -d= -f1`. Cargar un .env: `set -a; . ./.env; set +a`, no `export $(…)`, que si sale vacío lista todo. Si el usuario pidió verlo, añade `# {MARCA_PERMITE}` al comando."
            ));
        }
        registra(en, "secretos-permitida", ev, que);
    }
    let e = escanea(&t);
    if e.permitidas > 0 {
        registra(
            en,
            "secretos-permitida",
            ev,
            &format!("{} línea(s)", e.permitidas),
        );
    }
    let (deniega, informa): (Vec<&Hallazgo>, Vec<&Hallazgo>) =
        e.hallazgos.iter().partition(|h| es_prefijo(h.regla));
    if !informa.is_empty() {
        registra(en, "secretos-b", ev, &resume(&informa));
    }
    if deniega.is_empty() {
        return Decision::Allow;
    }
    let resumen = resume(&deniega);
    registra(en, "secretos-deny", ev, &resumen);
    Decision::Deny(format!(
        "Reflejo secretos: {resumen}. Una clave no va en un comando ni en un fichero: guárdala en ~/.secrets.zsh (600), escríbela con `read -rs` y usa la variable. Si es un fixture falso, pon `{MARCA_PERMITE}` en esa línea."
    ))
}
