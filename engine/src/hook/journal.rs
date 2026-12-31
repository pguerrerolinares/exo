//! Journal de eventos del hook: un JSONL por sesión bajo `<state_dir>/sessions/`.
//!
//! Cada registro es una única `write()` sobre un fichero `O_APPEND`: así varios
//! procesos del hook (uno por evento) no entrelazan líneas. No hay lock.

use super::dirs_commit::dirs_de_commit;
use super::evento::{Clase, Entorno, Evento, Harness};
use crate::obsolescencia::formatea_rfc3339_utc;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const CMD_MAX_BYTES: usize = 200;
const LECTURA_MAX_BYTES: u64 = 2 * 1024 * 1024;
const GC_EDAD: Duration = Duration::from_secs(14 * 86_400);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Registro {
    pub ts: String,
    /// `"tool"`, `"warn"`, `"event"` o `"mark"`.
    pub kind: String,
    pub tool: String,
    pub clase: String,
    pub cmd: String,
    pub paths: Vec<String>,
    pub ok: Option<bool>,
    pub agent_id: String,
    pub code: String,
    /// Dónde creó commits el comando (`dirs_commit`), relativo a `cwd` o absoluto. Sale del
    /// comando entero: `cmd` va cortado.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub git_dirs: Vec<String>,
    /// cwd del evento. Solo se guarda con `git_dirs`, que es quien lo necesita: en cada línea
    /// gastaría la ventana de `LECTURA_MAX_BYTES`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cwd: String,
}

pub struct Lectura {
    pub registros: Vec<Registro>,
    pub truncado: bool,
}

pub fn ruta(en: &Entorno, h: Harness, session_id: &str) -> PathBuf {
    // El session_id viene del harness: sin sanitizar permitiría `../`.
    let limpio: String = session_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    en.state_dir
        .join("sessions")
        .join(format!("{}-{limpio}.jsonl", h.nombre()))
}

/// Centinela por sesión y código: un fichero vacío junto al journal que permite saber
/// «ya avisé» sin leer ni parsear el journal (hasta 2 MB) en cada evento.
fn ruta_centinela(en: &Entorno, h: Harness, session_id: &str, code: &str) -> PathBuf {
    let mut p = ruta(en, h, session_id).into_os_string();
    p.push(format!(".{code}.ok"));
    PathBuf::from(p)
}

pub fn centinela_existe(en: &Entorno, h: Harness, session_id: &str, code: &str) -> bool {
    ruta_centinela(en, h, session_id, code).exists()
}

/// Mejor esfuerzo: sin centinela el journal sigue siendo la fuente de verdad.
pub fn escribe_centinela(en: &Entorno, h: Harness, session_id: &str, code: &str) {
    let ruta = ruta_centinela(en, h, session_id, code);
    // El primer evento de un state dir nuevo puede ser un centinela, antes que cualquier journal.
    if let Some(dir) = ruta.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = File::create(ruta);
}

/// Borra los centinelas de la sesión cuyo código empieza por `prefijo`. Mejor esfuerzo.
pub fn borra_centinelas(en: &Entorno, h: Harness, session_id: &str, prefijo: &str) {
    let base = ruta_centinela(en, h, session_id, prefijo);
    let (Some(dir), Some(inicio)) = (base.parent(), base.file_name()) else {
        return;
    };
    // `ruta_centinela` añade `.ok`: el prefijo de fichero es lo de delante.
    let inicio = inicio.to_string_lossy();
    let inicio = inicio.trim_end_matches(".ok");
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(inicio) {
            let _ = fs::remove_file(e.path());
        }
    }
}

pub fn registra_tool(en: &Entorno, ev: &Evento, ok: Option<bool>) -> std::io::Result<()> {
    escribe(en, ev, "tool", ok, "")
}

pub fn registra_warn(en: &Entorno, ev: &Evento, code: &str) -> std::io::Result<()> {
    escribe(en, ev, "warn", None, code)
}

/// Registra un evento sin herramienta (`UserPromptSubmit`, `PostCompact`); `code` lleva el nombre del evento.
pub fn registra_evento(en: &Entorno, ev: &Evento) -> std::io::Result<()> {
    escribe(en, ev, "event", None, ev.kind.nombre())
}

/// Marca de sesión (`post-compact`, `post-compact-consumed`).
pub fn registra_marca(en: &Entorno, ev: &Evento, code: &str) -> std::io::Result<()> {
    escribe(en, ev, "mark", None, code)
}

/// Hay un `post-compact` posterior al último `post-compact-consumed` del mismo `agent_id`.
pub fn marca_pendiente(en: &Entorno, ev: &Evento) -> bool {
    let Ok(Some(l)) = lee(en, ev.harness, &ev.session_id, &ev.agent_id) else {
        return false;
    };
    l.registros
        .iter()
        .rev()
        .find(|r| {
            r.kind == "mark" && (r.code == "post-compact" || r.code == "post-compact-consumed")
        })
        .is_some_and(|r| r.code == "post-compact")
}

fn escribe(
    en: &Entorno,
    ev: &Evento,
    kind: &str,
    ok: Option<bool>,
    code: &str,
) -> std::io::Result<()> {
    let epoch = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let git_dirs = ev
        .tool
        .as_ref()
        .filter(|t| kind == "tool" && t.clase == Clase::Shell)
        .and_then(|t| Some((t, t.command.as_deref()?)))
        .map(|(t, c)| {
            dirs_de_commit(
                c,
                Path::new(&ev.cwd),
                &en.rutas.home,
                t.nombre == "PowerShell",
            )
        })
        .unwrap_or_default();
    let cwd = if git_dirs.is_empty() {
        String::new()
    } else {
        ev.cwd.clone()
    };
    let reg = Registro {
        ts: formatea_rfc3339_utc(epoch),
        kind: kind.into(),
        tool: ev
            .tool
            .as_ref()
            .map(|t| t.nombre.clone())
            .unwrap_or_default(),
        clase: ev
            .tool
            .as_ref()
            .map(|t| t.clase.nombre().to_string())
            .unwrap_or_default(),
        cmd: ev
            .tool
            .as_ref()
            .and_then(|t| t.command.as_deref())
            .map(|c| trunca_utf8(&crate::secretos::redacta(c)))
            .unwrap_or_default(),
        paths: ev
            .tool
            .as_ref()
            .map(|t| t.paths.clone())
            .unwrap_or_default(),
        ok,
        agent_id: ev.agent_id.clone(),
        code: code.into(),
        git_dirs,
        cwd,
    };
    let mut linea = serde_json::to_vec(&reg).map_err(std::io::Error::other)?;
    linea.push(b'\n');

    let p = ruta(en, ev.harness, &ev.session_id);
    let dir = p.parent().expect("ruta() siempre cuelga de sessions/");
    fs::create_dir_all(dir)?;
    // El GC va solo al crear la sesión: el coste no se paga en cada evento.
    if !p.exists() {
        gc(dir);
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)?
        .write_all(&linea)
}

fn trunca_utf8(s: &str) -> String {
    let mut fin = s.len().min(CMD_MAX_BYTES);
    while !s.is_char_boundary(fin) {
        fin -= 1;
    }
    s[..fin].to_string()
}

fn gc(dir: &std::path::Path) {
    let Ok(entradas) = fs::read_dir(dir) else {
        return;
    };
    let ahora = SystemTime::now();
    for e in entradas.flatten() {
        let vieja = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| ahora.duration_since(t).ok())
            .is_some_and(|edad| edad > GC_EDAD);
        if vieja {
            let _ = fs::remove_file(e.path());
        }
    }
}

pub fn lee(
    en: &Entorno,
    h: Harness,
    session_id: &str,
    agent_id: &str,
) -> std::io::Result<Option<Lectura>> {
    lee_filtrando(en, h, session_id, Some(agent_id))
}

/// Como `lee`, pero con los registros de TODOS los `agent_id` (sesión principal y subagentes).
pub fn lee_todos(en: &Entorno, h: Harness, session_id: &str) -> std::io::Result<Option<Lectura>> {
    lee_filtrando(en, h, session_id, None)
}

fn lee_filtrando(
    en: &Entorno,
    h: Harness,
    session_id: &str,
    agent_id: Option<&str>,
) -> std::io::Result<Option<Lectura>> {
    let mut f = match File::open(ruta(en, h, session_id)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let len = f.metadata()?.len();
    let truncado = len > LECTURA_MAX_BYTES;
    if truncado {
        f.seek(SeekFrom::Start(len - LECTURA_MAX_BYTES))?;
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    // La primera línea tras el corte queda partida y no parsea: se salta como cualquier corrupta.
    let registros = buf
        .split(|&b| b == b'\n')
        .filter_map(|l| serde_json::from_slice::<Registro>(l).ok())
        .filter(|r| agent_id.is_none_or(|a| r.agent_id == a))
        .collect();
    Ok(Some(Lectura {
        registros,
        truncado,
    }))
}

/// Prefijo de la línea testigo que imprime `red-witness` al final de su salida.
const TESTIGO_RED: &str = "exo-red-witness exit=";

/// Exit del último `red-witness` que aparece en la salida de la herramienta
/// (`tool_response.stdout`/`stderr` en `PostToolUse`, `error` en `PostToolUseFailure`).
/// Solo cuenta una línea entera `exo-red-witness exit=N`; el texto del comando no se mira,
/// así que escribir la línea en el comando no la falsifica.
pub fn testigo_red(crudo: &str) -> Option<i32> {
    let v: serde_json::Value = serde_json::from_str(crudo).ok()?;
    let txt = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap_or("");
    [
        txt("/tool_response/stdout"),
        txt("/tool_response/stderr"),
        txt("/error"),
    ]
    .iter()
    .flat_map(|s| s.lines())
    .filter_map(|l| l.trim().strip_prefix(TESTIGO_RED)?.parse::<i32>().ok())
    .next_back()
}
