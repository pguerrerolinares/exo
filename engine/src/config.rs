//! Config propia de exo (`~/.exo/config.toml`).
//!
//! Sustituye la lectura RO de `~/.basic-memory/config.json` que hacían
//! `kb_desde_config`, `config_embeddings` y `min_similitud_de_config`. Ese
//! acoplamiento era el bloqueante de M5b: el sustituto no puede depender del
//! sustituido para arrancar.
//!
//! Precedencia (spec §G1): `flag CLI > env > este fichero > error accionable`.
//! La parte `flag > env` la resuelve el llamador en `main.rs`; aquí vive el
//! último escalón. **Sin defaults inventados**: un default silencioso es la
//! clase de fallo que este proyecto existe para no volver a tener.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, PartialEq)]
pub struct Config {
    pub schema_version: u32,
    pub kb: Kb,
    pub index: Index,
    pub embeddings: Embeddings,
    /// Fuera del parseo estricto: un `[uso]` con errata no debe romper los
    /// comandos (solo afecta a los hooks). Lo rellena `carga_desde`.
    #[serde(skip)]
    pub uso: Uso,
    /// Por qué `[uso]` cayó a los defaults; `exo config` y `exo doctor` lo muestran.
    #[serde(skip)]
    pub uso_error: Option<String>,
}

/// Piezas de "uso forzado de la KB" (`[uso]`), conmutables una a una para
/// poder atribuir el efecto de cada una (spec kb-uso-forzado §3.5).
///
/// Sección o campo ausente = defaults de la spec, NO inventados aquí:
/// `mapa=true`, `compromiso=false`, `bloqueo=false` (fase 1 del despliegue
/// escalonado). El dueño sube de fase editando `~/.exo/config.toml`.
#[derive(Debug, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Uso {
    pub mapa: bool,
    pub compromiso: bool,
    pub bloqueo: bool,
    /// Cap en bytes del mapa; `None` = `mapa::MAPA_CAP_DEFECTO`. `EXO_MAPA_CAP` manda.
    pub mapa_cap: Option<usize>,
}

impl Default for Uso {
    fn default() -> Self {
        Uso {
            mapa: true,
            compromiso: false,
            bloqueo: false,
            mapa_cap: None,
        }
    }
}

/// `[uso]` de la config en `ruta`, sin exigir el resto de secciones: el hook
/// no debe perder las piezas porque falte `[embeddings]`. Fichero ausente o
/// ilegible = defaults (el hook nunca falla por esto; `exo config` sí
/// reporta el error real).
pub fn uso_desde(ruta: &Path) -> Uso {
    uso_con_error(ruta).0
}

/// Como `uso_desde`, más el error si el fichero existe pero su `[uso]` (o el
/// TOML) no se puede leer: el hook mantiene los defaults pero lo registra.
/// Fichero ausente o sin `[uso]` no es error.
pub fn uso_con_error(ruta: &Path) -> (Uso, Option<String>) {
    let Ok(contenido) = std::fs::read_to_string(ruta) else {
        return (Uso::default(), None);
    };
    match toml::from_str::<toml::Value>(&contenido) {
        Ok(v) => uso_de_valor(&v),
        Err(e) => (Uso::default(), Some(format!("toml: {e}"))),
    }
}

fn uso_de_valor(valor: &toml::Value) -> (Uso, Option<String>) {
    match valor.get("uso").cloned().map(|u| u.try_into::<Uso>()) {
        Some(Err(e)) => (Uso::default(), Some(format!("[uso]: {e}"))),
        Some(Ok(u)) => (u, None),
        None => (Uso::default(), None),
    }
}

/// Captura automática de sesiones (`[captura]`). Cada campo ausente cae al
/// siguiente escalón de `captura::ajustes` (env > esto > default).
#[derive(Debug, Deserialize, PartialEq, Eq, Clone, Copy, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Captura {
    pub activa: Option<bool>,
    /// Segundos sin actividad tras los que un borrador sin cerrar se promueve.
    pub ociosa_s: Option<u64>,
    /// Entregar al arrancar los apuntes de sesiones previas (bloque de `SessionStart`).
    pub entrega: Option<bool>,
    /// Opt-in: entregar también la primera línea del cierre del agente (texto sin verificar).
    pub entrega_cierre: Option<bool>,
}

/// `[captura]` de la config en `ruta`, tolerante como `uso_con_error`: ausente,
/// ilegible o con errata = defaults más el motivo; nunca rompe un comando.
pub fn captura_con_error(ruta: &Path) -> (Captura, Option<String>) {
    let Ok(contenido) = std::fs::read_to_string(ruta) else {
        return (Captura::default(), None);
    };
    match toml::from_str::<toml::Value>(&contenido) {
        Ok(v) => match v.get("captura").cloned().map(|c| c.try_into::<Captura>()) {
            Some(Err(e)) => (Captura::default(), Some(format!("[captura]: {e}"))),
            Some(Ok(c)) => (c, None),
            None => (Captura::default(), None),
        },
        Err(e) => (Captura::default(), Some(format!("toml: {e}"))),
    }
}

/// `[captura]` de la config por defecto (`$EXO_CONFIG` o `~/.exo/config.toml`).
pub fn captura_efectiva() -> Captura {
    let Ok(r) = ruta_config() else {
        return Captura::default();
    };
    match captura_con_error(&r) {
        // Una sección `[captura]` con errata falla en cerrado: quien escribió `entrega = "no"`
        // quería apagar, y lo automático escribe en un repo compartido. El resto de comandos
        // no se entera (la sección sigue siendo tolerante).
        (_, Some(_)) => Captura {
            activa: Some(false),
            entrega: Some(false),
            entrega_cierre: Some(false),
            ociosa_s: None,
        },
        (c, None) => c,
    }
}

/// `[uso]` de la config por defecto (`$EXO_CONFIG` o `~/.exo/config.toml`).
pub fn uso_efectivo() -> (Uso, Option<String>) {
    ruta_config().map(|r| uso_con_error(&r)).unwrap_or_default()
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Kb {
    pub path: PathBuf,
    /// Prefijo de permalink. **Explícito, no derivado de `path.file_name()`**:
    /// cierra el disenso abierto del gate M4, donde la spec §3.1 afirmaba que
    /// salía de la config y el código lo sacaba del nombre del directorio.
    /// Hoy coinciden; el día que no, reventaba en silencio.
    pub name: String,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Index {
    pub db: PathBuf,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Embeddings {
    /// `false` = índice solo de texto: `exo index` no carga el modelo ni escribe
    /// vectores, y la búsqueda hybrid sale de FTS con aviso. Pensado para
    /// contenedores efímeros. Ausente = `true`.
    #[serde(default = "activado")]
    pub enabled: bool,
    pub model: String,
    pub dims: usize,
    pub min_similarity: f64,
}

fn activado() -> bool {
    true
}

/// Ruta del fichero de config: `$EXO_CONFIG` si está definida, si no
/// `~/.exo/config.toml`.
pub fn ruta_config() -> Result<PathBuf> {
    if let Ok(v) = std::env::var("EXO_CONFIG") {
        // Una variable definida pero vacía se trata como no definida: cae al
        // default en vez de intentar leer un fichero en la ruta vacía.
        if !v.is_empty() {
            return Ok(PathBuf::from(v));
        }
    }
    Ok(crate::home_dir()
        .context("sin HOME: no se puede localizar ~/.exo/config.toml")?
        .join(".exo/config.toml"))
}

/// Expande un `~` inicial a `$HOME`. Cualquier otra ruta se devuelve intacta
/// —incluidas las absolutas de Windows, que llevan dos puntos y no tilde.
pub fn expande_tilde(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(resto) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\"))
        && let Some(home) = crate::home_dir()
    {
        return home.join(resto);
    }
    p.to_path_buf()
}

/// Carga y valida la config de una ruta concreta. Es donde vive la lógica;
/// `carga()` solo resuelve la ruta. Separarlas permite testear el parseo y
/// los mensajes de error SIN tocar el entorno del proceso, que es global y
/// compartido entre los tests que cargo corre en paralelo.
///
/// Errores accionables por contrato: el de fichero ausente nombra el comando
/// que lo crea, el de clave ausente nombra la clave y la ruta.
pub fn carga_desde(ruta: &Path) -> Result<Config> {
    let contenido = std::fs::read_to_string(ruta).map_err(|e| {
        anyhow::anyhow!(
            "no encuentro la config de exo en {} ({e}).\n\
             Créala con `exo init --from-basic-memory` si vienes de basic-memory, \
             o con `exo init --kb <ruta> --name <nombre>`.",
            ruta.display()
        )
    })?;
    // Dos errores distintos con dos mensajes distintos: un TOML corrupto no
    // debe disfrazarse de "te falta una clave", que manda al usuario a buscar
    // donde no es.
    let valor: toml::Value = toml::from_str(&contenido)
        .with_context(|| format!("{} no es TOML válido", ruta.display()))?;
    let (uso, uso_error) = uso_de_valor(&valor);
    let mut cfg: Config = valor.try_into().map_err(|e| {
        anyhow::anyhow!("config incompleta o mal tipada en {}: {e}", ruta.display())
    })?;
    cfg.uso = uso;
    cfg.uso_error = uso_error;
    Ok(cfg)
}

/// Carga la config de la ruta por defecto (`$EXO_CONFIG` o `~/.exo/config.toml`).
pub fn carga() -> Result<Config> {
    carga_desde(&ruta_config()?)
}
