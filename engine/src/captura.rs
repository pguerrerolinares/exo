//! Captura automática de sesiones: cada `Stop` deja un borrador fuera de la KB y un
//! barrendero desacoplado lo promueve a una bandeja `tier: log` por autor
//! (`log/sesiones-<autor>.md`). Todo es best-effort: nada de aquí puede romper un hook.
//!
//! Tres invariantes que el resto del módulo da por sentados:
//! - un borrador con trabajo solo sale de la cola cuando su entrada está en la bandeja o no
//!   hay nada que escribir; lo decide `destino`, y solo `barrido` retira borradores. Cualquier
//!   otro desenlace (KB ausente, escritura fallida, rechazo) lo devuelve a `pendientes/`;
//! - la KB (ruta, nombre, `activa`) la fija la sesión al anotar el borrador; el barrendero
//!   hereda el entorno de OTRA sesión y no vuelve a resolverla (`docs/instalacion.md`: varias
//!   KB comparten `~/.exo/state`);
//! - un solo barrendero escribe a la vez (`barre.lock`), o sus `git commit` chocan en
//!   `.git/index.lock` y la bandeja queda modificada sin commitear.
//!
//! El libro de asientos (`<state_dir>/memoria-log.jsonl`) es la fuente de `exo captura tasa`:
//! se escribe también con la captura apagada, porque esa es la línea base.

use crate::config;
use crate::hook::evento::{Clase, Entorno, Evento, Harness};
use crate::hook::journal;
use crate::obsolescencia::{epoch_utc_de_iso8601, formatea_rfc3339_utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

const MENSAJE_MAX_BYTES: usize = 2000;
const OCIOSA_DEFECTO_S: u64 = 1800;
const RECLAMO_CADUCA_S: u64 = 3600;
/// Tope de reintentos de un borrador que no llega a la KB: la mitad de la vida del journal
/// (14 días), para que cada reintento aún tenga de dónde componer la entrada.
const APLAZADO_CADUCA_S: i64 = 7 * 86_400;
/// Mismo techo caliente que `exo rotate`: al pasarlo, la bandeja se rota.
const BANDEJA_MAX_BYTES: u64 = 40960;
/// Lo que queda en la bandeja tras rotar. Menor que el techo a propósito (histéresis): con el
/// mismo valor, cada sesión siguiente volvía a pasar el techo y creaba otro fichero de archivo.
const BANDEJA_CALIENTE_BYTES: i64 = 20480;
/// Turnos (un `Stop` cada uno) que el borrador recuerda para los hitos; los más viejos caen.
const TURNOS_MAX: usize = 16;
/// Cota del mensaje guardado por turno: solo hace falta su primera línea con sentido.
const TURNO_MENSAJE_BYTES: usize = 300;
/// Cota del conjunto de mensajes de turnos: el borrador se reescribe en cada `Stop`.
const TURNOS_MAX_BYTES: usize = 4096;
const HITOS_MAX: usize = 3;
const CANDADO_ESPERA: Duration = Duration::from_secs(30);
const GIT_LECTURA: Duration = Duration::from_secs(10);
const GIT_COMMIT: Duration = Duration::from_secs(60);
const COMMIT_INTENTOS: u32 = 5;
const CUERPO_MAX_LINEAS: usize = 14;
const MIN_SESIONES_VEREDICTO: usize = 20;
const TASA_MINIMA: f64 = 0.80;
/// Alcance (sesiones que recibieron apuntes / con arranque y entrega activa) por debajo del
/// cual la entrega se da por invalidada. El acierto se publica como dato, sin umbral.
const ALCANCE_MINIMO: f64 = 0.30;
const SOLO_RUTAS_MAXIMO: f64 = 0.30;
/// Días que un apunte automático puede esperar en la bandeja a que `/distill` lo lleve al canon
/// (cadencia semanal más una semana de holgura). Pasado eso, la captura no cumple: los apuntes
/// existen pero no llegan a ninguna nota que se lea.
const CONSOLIDACION_MAX_DIAS: i64 = 14;
/// Tag que `/distill` mueve al terminar cada pasada (skills/distill/SKILL.md, paso 3).
const TAG_DISTILL: &str = "distill/last";
/// Asunto de los commits del barrendero (`commitea`): firma el dueño, pero no son trabajo de
/// la sesión que los ve en su tramo.
const ASUNTO_BARRIDO: &str = "log(sesiones): captura automática";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ajustes {
    pub activa: bool,
    pub ociosa_s: u64,
    pub entrega: bool,
    /// Opt-in (apagado por defecto): los apuntes de arranque llevan también la primera línea
    /// del cierre del agente. Es texto del modelo sin verificar que llega a sesiones de otros.
    pub entrega_cierre: bool,
}

/// Env (`EXO_CAPTURA`, `EXO_CAPTURA_OCIOSA_S`, ya leídas en `Seams`) > `[captura]` > default.
pub fn ajustes(en: &Entorno) -> Ajustes {
    let cfg = en.seams.captura.unwrap_or_else(config::captura_efectiva);
    Ajustes {
        activa: en.seams.captura_activa.or(cfg.activa).unwrap_or(true),
        ociosa_s: en
            .seams
            .captura_ociosa_s
            .or(cfg.ociosa_s)
            .unwrap_or(OCIOSA_DEFECTO_S),
        entrega: en.seams.captura_entrega.or(cfg.entrega).unwrap_or(true),
        entrega_cierre: en
            .seams
            .captura_entrega_cierre
            .or(cfg.entrega_cierre)
            .unwrap_or(false),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Borrador {
    pub harness: String,
    pub session_id: String,
    pub cwd: String,
    pub inicio_ts: String,
    pub ultimo_ts: String,
    pub cerrada: bool,
    pub ultimo_mensaje: Option<String>,
    /// Ruta absoluta de la KB de la sesión; `None` si no tenía.
    pub kb: Option<String>,
    pub kb_nombre: Option<String>,
    pub activa: bool,
    /// Un elemento por `Stop`, del más viejo al más nuevo, acotado por `TURNOS_MAX` y
    /// `TURNOS_MAX_BYTES`. Borradores anteriores a este campo se leen con la lista vacía.
    pub turnos: Vec<Turno>,
    /// Segundos desde el arranque del sistema en el último `Stop` (reloj monotónico, no salta
    /// con el de pared). `None` donde no hay `/proc/uptime`.
    pub mono_stop: Option<f64>,
}

/// Cierre de un turno: cuándo fue su `Stop` y qué dijo (truncado).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Turno {
    pub ts: String,
    pub mensaje: String,
}

/// Una línea de `memoria-log.jsonl`: qué pasó con un tramo de una sesión.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Asiento {
    pub ts: String,
    pub harness: String,
    pub session_id: String,
    pub tramo: u32,
    pub trabajo: bool,
    /// `manual` | `auto` | `ninguna`.
    pub memoria: String,
    pub razon: Option<String>,
    /// `resumen` | `commits` | `solo-rutas`; solo con `memoria=auto`.
    pub contenido: Option<String>,
    pub commit: bool,
    pub nota: Option<String>,
    pub secreto_omitido: bool,
    /// Último `ts` del journal que este tramo consumió: el siguiente tramo empieza después.
    pub corte: Option<String>,
    /// Si el tramo editó algún fichero de los entregados al arrancar (solo rutas bajo la raíz
    /// del repo). `None`: no hubo entrega con ficheros.
    pub retoma: Option<bool>,
}

fn dir_captura(en: &Entorno) -> PathBuf {
    en.state_dir.join("captura")
}

fn dir_pendientes(en: &Entorno) -> PathBuf {
    dir_captura(en).join("pendientes")
}

fn ruta_libro(en: &Entorno) -> PathBuf {
    en.state_dir.join("memoria-log.jsonl")
}

pub(crate) fn limpio(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn nombre_borrador(harness: &str, sid: &str) -> String {
    format!("{harness}-{}.json", limpio(sid))
}

fn ahora_epoch() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn escribe_atomico(destino: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let padre = destino.parent().expect("rutas de captura con padre");
    fs::create_dir_all(padre)?;
    let tmp = padre.join(format!(
        ".{}.{}.tmp",
        destino.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, destino).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn trunca_utf8(s: &str, max: usize) -> &str {
    &s[..s.floor_char_boundary(max)]
}

pub(crate) fn kb_de(en: &Entorno) -> Option<PathBuf> {
    let p = en
        .seams
        .exo_kb
        .clone()
        .or_else(|| crate::kb_desde_config().ok())?;
    std::path::absolute(&p).ok().or(Some(p))
}

fn kb_nombre_de(en: &Entorno) -> Option<String> {
    en.seams
        .exo_kb_name
        .clone()
        .or_else(|| config::carga().ok().map(|c| c.kb.name))
}

/// Upsert atómico del borrador de la sesión de `ev` (un `Stop`). Conserva `inicio_ts`.
/// Congela además la KB y `activa` de ESTA sesión: ver el invariante del módulo.
pub fn anota_borrador(en: &Entorno, ev: &Evento) -> std::io::Result<()> {
    let ajustes = ajustes(en);
    let ruta = dir_pendientes(en).join(nombre_borrador(ev.harness.nombre(), &ev.session_id));
    let ahora = formatea_rfc3339_utc(ahora_epoch());
    let previo: Option<Borrador> = fs::read(&ruta)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let mensaje = serde_json::from_str::<serde_json::Value>(&ev.crudo)
        .ok()
        .and_then(|v| {
            v.get("last_assistant_message")
                .and_then(|m| m.as_str())
                .map(|m| trunca_utf8(m, MENSAJE_MAX_BYTES).to_string())
        })
        .filter(|_| ajustes.activa);
    let mut turnos = previo
        .as_ref()
        .map(|p| p.turnos.clone())
        .unwrap_or_default();
    turnos.push(Turno {
        ts: ahora.clone(),
        mensaje: mensaje
            .as_deref()
            .map(|m| trunca_utf8(m, TURNO_MENSAJE_BYTES).to_string())
            .unwrap_or_default(),
    });
    // El último siempre queda: su mensaje (`TURNO_MENSAJE_BYTES`) no llega solo al techo.
    while turnos.len() > TURNOS_MAX
        || turnos.iter().map(|t| t.mensaje.len()).sum::<usize>() > TURNOS_MAX_BYTES
    {
        turnos.remove(0);
    }
    let b = Borrador {
        harness: ev.harness.nombre().into(),
        session_id: ev.session_id.clone(),
        cwd: ev.cwd.clone(),
        inicio_ts: previo
            .map(|p| p.inicio_ts)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| ahora.clone()),
        ultimo_ts: ahora,
        cerrada: false,
        ultimo_mensaje: mensaje,
        kb: kb_de(en).map(|p| p.display().to_string()),
        kb_nombre: kb_nombre_de(en),
        activa: ajustes.activa,
        turnos,
        mono_stop: mono_ahora(),
    };
    escribe_atomico(
        &ruta,
        &serde_json::to_vec(&b).map_err(std::io::Error::other)?,
    )
}

/// Marca el borrador como cerrado (`SessionEnd`): elegible sin esperar a la ociosidad.
/// Sin borrador no hace nada: no hubo ningún `Stop` que lo creara.
pub fn cierra_borrador(en: &Entorno, harness: Harness, sid: &str) -> std::io::Result<()> {
    let ruta = dir_pendientes(en).join(nombre_borrador(harness.nombre(), sid));
    let Ok(bytes) = fs::read(&ruta) else {
        return Ok(());
    };
    let mut b: Borrador = serde_json::from_slice(&bytes).map_err(std::io::Error::other)?;
    b.cerrada = true;
    escribe_atomico(
        &ruta,
        &serde_json::to_vec(&b).map_err(std::io::Error::other)?,
    )
}

/// Un `read_dir`: el hook lo llama en cada evento.
pub fn hay_pendientes(en: &Entorno) -> bool {
    fs::read_dir(dir_pendientes(en)).is_ok_and(|d| {
        d.flatten()
            .any(|e| !e.file_name().to_string_lossy().starts_with('.'))
    })
}

fn lista_json(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy();
            !n.starts_with('.') && n.ends_with(".json")
        })
        .collect();
    v.sort();
    v
}

fn epoch_de_ts(ts: &str) -> Option<i64> {
    epoch_utc_de_iso8601(ts).ok()
}

fn mtime_epoch(p: &Path) -> Option<i64> {
    let t = fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs() as i64)
}

fn harness_de(nombre: &str) -> Option<Harness> {
    match nombre {
        "claude" => Some(Harness::Claude),
        "codex" => Some(Harness::Codex),
        _ => None,
    }
}

/// Segundos desde el arranque (`/proc/uptime`): no salta atrás como el reloj de pared (WSL2,
/// ~2 s). `None` fuera de Linux.
fn mono_ahora() -> Option<f64> {
    fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Cerrado, o sin latido desde hace `ociosa_s`. El mtime del journal (se mueve en cada
/// herramienta y prompt, subagentes incluidos) solo cuenta si es POSTERIOR al último `Stop`:
/// hay un turno en curso y sin él se barrería a medias. Si no, el tiempo desde el `Stop` es
/// el mayor entre el de pared y el monotónico: un salto atrás del reloj de pared no lo
/// retrasa. Tras un reinicio el monotónico sale negativo y nunca gana.
fn elegible(en: &Entorno, b: &Borrador, ahora: i64, ociosa_s: u64) -> bool {
    if b.cerrada {
        return true;
    }
    let ultimo = epoch_de_ts(&b.ultimo_ts).unwrap_or(0);
    let journal = harness_de(&b.harness)
        .and_then(|h| mtime_epoch(&journal::ruta(en, h, &b.session_id)))
        .unwrap_or(0);
    let ociosa = ociosa_s as i64;
    if journal > ultimo {
        return ahora - journal >= ociosa;
    }
    let mono = match (b.mono_stop, mono_ahora()) {
        (Some(antes), Some(ahora_m)) => (ahora_m - antes) as i64,
        _ => i64::MIN,
    };
    (ahora - ultimo).max(mono) >= ociosa
}

/// Devuelve a `pendientes/` los reclamos de más de 1 h (barrendero muerto a medias). Si ya
/// hay un borrador más nuevo con ese nombre, el viejo va a `rotos/`: no se pisa.
fn recupera_reclamos(en: &Entorno, ahora: i64) {
    let base = dir_captura(en);
    for p in lista_json(&base.join("en-curso")) {
        let vieja = mtime_epoch(&p).is_some_and(|m| ahora - m >= RECLAMO_CADUCA_S as i64);
        if !vieja {
            continue;
        }
        let nombre = p.file_name().unwrap_or_default().to_owned();
        let vuelta = base.join("pendientes").join(&nombre);
        let _ = fs::create_dir_all(base.join("pendientes"));
        if vuelta.exists() {
            aparta(en, &p, "rotos");
        } else {
            let _ = fs::rename(&p, vuelta);
        }
    }
}

/// Saca `p` de la cola sin borrarlo: `rotos/` (ilegible o pisado) o `caducados/`.
fn aparta(en: &Entorno, p: &Path, a: &str) {
    let dir = dir_captura(en).join(a);
    let _ = fs::create_dir_all(&dir);
    let nombre = p.file_name().unwrap_or_default().to_string_lossy();
    let _ = fs::rename(p, dir.join(format!("{}-{nombre}", ahora_epoch())));
}

/// Borradores elegibles (los ilegibles también: `barre` los aparta a `rotos/`).
fn elegibles(en: &Entorno, ahora: i64, ociosa_s: u64) -> Vec<PathBuf> {
    lista_json(&dir_pendientes(en))
        .into_iter()
        .filter(|p| match fs::read(p) {
            Ok(bytes) => serde_json::from_slice::<Borrador>(&bytes)
                .map(|b| elegible(en, &b, ahora, ociosa_s))
                .unwrap_or(true),
            Err(_) => false,
        })
        .collect()
}

fn toma_candado(en: &Entorno) -> Option<File> {
    let ruta = dir_captura(en).join("barre.lock");
    fs::create_dir_all(ruta.parent()?).ok()?;
    let f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&ruta)
        .ok()?;
    let limite = Instant::now() + CANDADO_ESPERA;
    loop {
        match f.try_lock() {
            Ok(()) => return Some(f),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < limite => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(_) => return None,
        }
    }
}

/// Qué hace el barrendero con un borrador ya procesado.
#[derive(Debug, PartialEq, Eq)]
enum Destino {
    /// Asentado: la memoria existe o no hay nada que escribir. El borrador se borra.
    Retira,
    /// Había trabajo y no llegó a la KB: vuelve a `pendientes/` sin asiento.
    Reintenta,
    /// Lleva `APLAZADO_CADUCA_S` sin llegar: se asienta sin memoria y va a `caducados/`.
    Caduca,
}

/// ÚNICO sitio que decide si un borrador sale de la cola. Lista cerrada de desenlaces que lo
/// permiten; una razón nueva en `promueve` cae en reintento sin que nadie se acuerde de ella.
fn destino(a: &Asiento, b: &Borrador, ahora: i64) -> Destino {
    let nada_pendiente = !a.trabajo
        || matches!(a.memoria.as_str(), "manual" | "auto")
        || matches!(a.razon.as_deref(), Some("desactivada" | "sin-kb"));
    if nada_pendiente {
        Destino::Retira
    } else if ahora - epoch_de_ts(&b.ultimo_ts).unwrap_or(0) >= APLAZADO_CADUCA_S {
        Destino::Caduca
    } else {
        Destino::Reintenta
    }
}

/// Devuelve un reclamo a `pendientes/` sin pisar un borrador más nuevo de la misma sesión
/// (un `Stop` durante el barrido): ese ya cubre el mismo journal, así que el viejo sobra.
fn devuelve(en_curso: &Path, pendiente: &Path) {
    match fs::hard_link(en_curso, pendiente) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
            let _ = fs::rename(en_curso, pendiente);
        }
        _ => {
            let _ = fs::remove_file(en_curso);
        }
    }
}

/// Resultado de un barrido: lo asentado en el libro y lo que vuelve a la cola.
#[derive(Debug, Default, Serialize)]
pub struct Barrido {
    pub asientos: Vec<Asiento>,
    /// Borradores con trabajo que no llegaron a la KB (`razon` dice por qué). Siguen en
    /// `pendientes/`, no están en el libro y los reintenta el siguiente barrido.
    pub aplazados: Vec<Asiento>,
}

/// Solo lo asentado; ver `barrido`.
pub fn barre(en: &Entorno, ahora: i64) -> Vec<Asiento> {
    barrido(en, ahora).asientos
}

/// Promueve a la KB los borradores elegibles y asienta cada uno. Sin elegibles, no toca nada
/// ni toma el candado; si no consigue el candado en 30 s sale vacío y lo reintenta el
/// siguiente hook.
pub fn barrido(en: &Entorno, ahora: i64) -> Barrido {
    let mut r = Barrido::default();
    let ociosa_s = ajustes(en).ociosa_s;
    recupera_reclamos(en, ahora);
    if elegibles(en, ahora, ociosa_s).is_empty() {
        return r;
    }
    let Some(_candado) = toma_candado(en) else {
        return r;
    };
    for p in elegibles(en, ahora, ociosa_s) {
        let en_curso = dir_captura(en)
            .join("en-curso")
            .join(p.file_name().unwrap_or_default());
        if en_curso.exists() || fs::create_dir_all(en_curso.parent().unwrap()).is_err() {
            continue;
        }
        // El rename es el reclamo: si otro barrendero se lo llevó, ENOENT y se salta.
        if fs::rename(&p, &en_curso).is_err() {
            continue;
        }
        let Some(b) = fs::read(&en_curso)
            .ok()
            .and_then(|x| serde_json::from_slice::<Borrador>(&x).ok())
        else {
            aparta(en, &en_curso, "rotos");
            continue;
        };
        let a = promueve(en, &b, ahora);
        match destino(&a, &b, ahora) {
            Destino::Retira => {
                anexa_asiento(en, &a);
                let _ = fs::remove_file(&en_curso);
                r.asientos.push(a);
            }
            Destino::Reintenta => {
                devuelve(&en_curso, &p);
                r.aplazados.push(a);
            }
            Destino::Caduca => {
                anexa_asiento(en, &a);
                aparta(en, &en_curso, "caducados");
                r.asientos.push(a);
            }
        }
    }
    r
}

fn anexa_asiento(en: &Entorno, a: &Asiento) {
    let Ok(mut linea) = serde_json::to_vec(a) else {
        return;
    };
    linea.push(b'\n');
    let _ = fs::create_dir_all(&en.state_dir);
    let _ = OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta_libro(en))
        .and_then(|mut f| f.write_all(&linea));
}

fn lee_libro(en: &Entorno) -> Vec<Asiento> {
    let mut s = String::new();
    if let Ok(mut f) = File::open(ruta_libro(en)) {
        let _ = f.read_to_string(&mut s);
    }
    s.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn promueve(en: &Entorno, b: &Borrador, ahora: i64) -> Asiento {
    let previos: Vec<Asiento> = lee_libro(en)
        .into_iter()
        .filter(|a| a.harness == b.harness && a.session_id == b.session_id)
        .collect();
    let tramo = previos.iter().map(|a| a.tramo).max().unwrap_or(0) + 1;
    let corte_previo = previos
        .iter()
        .max_by_key(|a| a.tramo)
        .map(|a| a.corte.clone().unwrap_or_else(|| a.ts.clone()));

    let mut a = Asiento {
        ts: formatea_rfc3339_utc(ahora),
        harness: b.harness.clone(),
        session_id: b.session_id.clone(),
        tramo,
        memoria: "ninguna".into(),
        ..Default::default()
    };

    let registros: Vec<journal::Registro> = harness_de(&b.harness)
        .and_then(|h| journal::lee_todos(en, h, &b.session_id).ok().flatten())
        .map(|l| {
            l.registros
                .into_iter()
                .filter(|r| {
                    corte_previo
                        .as_ref()
                        .is_none_or(|c| r.ts.as_str() > c.as_str())
                })
                .collect()
        })
        .unwrap_or_default();
    a.corte = registros
        .iter()
        .map(|r| r.ts.clone())
        .max()
        .or(corte_previo.clone());

    let ediciones: Vec<&journal::Registro> = registros
        .iter()
        .filter(|r| r.kind == "tool" && r.clase == Clase::FileEdit.nombre() && r.ok != Some(false))
        .collect();
    let inicio = registros
        .first()
        .map(|r| r.ts.clone())
        .filter(|_| tramo == 1)
        .or(corte_previo.as_ref().map(|c| desplaza_ts(c, 1)))
        .unwrap_or_else(|| b.inicio_ts.clone());
    // Un tramo sin registros no ejecutó nada: los commits de su ventana son de otro.
    let commits = match (&a.corte, registros.is_empty()) {
        (Some(hasta), false) => commits_propios(Path::new(&b.cwd), &inicio, hasta, GIT_LECTURA),
        _ => Vec::new(),
    };
    let (otros, dir_ausente) = match &a.corte {
        Some(hasta) => commits_en_otros_repos(b, &registros, &inicio, hasta),
        None => Default::default(),
    };
    let (en_kb, otros): (Vec<_>, Vec<_>) = otros.into_iter().partition(|o| es_la_kb(b, &o.0.raiz));
    let trabajo_fuera_de_kb = !ediciones.is_empty() || !commits.is_empty() || !otros.is_empty();
    a.trabajo = trabajo_fuera_de_kb || !en_kb.is_empty();
    if !a.trabajo {
        let shell = registros
            .iter()
            .any(|r| r.kind == "tool" && r.clase == Clase::Shell.nombre());
        // Sin el directorio (worktree borrado antes del barrido) no se pueden mirar sus commits: se
        // dice, en vez de darlo por una sesión sin trabajo.
        a.razon = Some(
            if shell && (dir_ausente || !Path::new(&b.cwd).is_dir()) {
                "cwd-ausente"
            } else if shell {
                "solo-shell"
            } else {
                "sin-trabajo"
            }
            .into(),
        );
        return a;
    }
    a.retoma = retoma_de(en, b, &ediciones);
    if registros
        .iter()
        .any(|r| r.kind == "mark" && r.code == "kb-escrita")
        || (!commits.is_empty() && cwd_en_kb(b))
        // Con más trabajo, un `git -C <kb> commit` no documenta la sesión (retocar una regla
        // no cuenta; ver `guards::captura::marca_kb`): el apunte se escribe igual.
        || !trabajo_fuera_de_kb
    {
        a.memoria = "manual".into();
        return a;
    }
    if !b.activa {
        a.razon = Some("desactivada".into());
        return a;
    }
    // La sesión no tenía KB: no hay dónde escribir ni lo habrá (definitivo, ver `destino`).
    let (Some(kb), Some(nombre_kb)) = (b.kb.as_deref().map(PathBuf::from), b.kb_nombre.as_deref())
    else {
        a.razon = Some("sin-kb".into());
        return a;
    };
    // La tenía y ahora no está (desmontada, movida, a medio clonar): se reintenta.
    if !kb.is_dir() {
        a.razon = Some("kb-ausente".into());
        return a;
    }

    let mut rutas_editadas: Vec<String> = Vec::new();
    for r in &ediciones {
        for p in &r.paths {
            if !rutas_editadas.contains(p) {
                rutas_editadas.push(p.clone());
            }
        }
    }
    let ts_ediciones: Vec<&str> = ediciones.iter().map(|r| r.ts.as_str()).collect();
    // Sin nada en el repo del cwd, el apunte es del repo donde se commiteó: titulado con el del
    // cwd no lo encontraría nadie, y la entrega descarta commits que ese repo no tiene.
    let mut donde = Path::new(&b.cwd);
    let mut commits = commits;
    let mut otros = otros.as_slice();
    if ediciones.is_empty()
        && commits.is_empty()
        && let Some(((repo, propios), resto)) = otros.split_first()
    {
        donde = &repo.raiz;
        commits = propios.clone();
        otros = resto;
    }
    // Un worktree del mismo repo repite asuntos (historia común) y no necesita apellido.
    let nombre = repo_de(donde, GIT_LECTURA).nombre;
    for (repo, ajenos) in otros {
        for c in ajenos {
            let c = if repo.nombre == nombre {
                c.clone()
            } else {
                format!("en {}: {c}", repo.nombre)
            };
            if !commits.contains(&c) {
                commits.push(c);
            }
        }
    }
    let e = compone_entrada(b, donde, tramo, &commits, &rutas_editadas, &ts_ediciones);
    a.secreto_omitido = e.secreto_omitido;
    a.contenido = Some(e.contenido.into());

    let autor = autor_de(&kb);
    let ruta_rel = format!("log/sesiones-{autor}.md");
    let mut rutas_git = vec![ruta_rel.clone()];
    if let Err(razon) = prepara_bandeja(&kb, &ruta_rel, &autor, nombre_kb, &mut rutas_git) {
        a.memoria = "ninguna".into();
        a.contenido = None;
        a.razon = Some(razon);
        return a;
    }
    match crate::escritor::escribe_append(&kb, &ruta_rel, &e.texto, false) {
        Ok(_) => {}
        Err(err) => match err.downcast_ref::<crate::escritor::Rechazo>() {
            // Ya estaba: un barrido anterior murió tras escribir y antes de asentar.
            Some(crate::escritor::Rechazo::CabeceraDuplicada { .. }) => {}
            Some(r) => {
                a.contenido = None;
                a.razon = Some(format!(
                    "rechazo-{}",
                    r.data()["reason"].as_str().unwrap_or("desconocido")
                ));
                return a;
            }
            None => {
                a.contenido = None;
                a.razon = Some("error-escritura".into());
                return a;
            }
        },
    }
    a.memoria = "auto".into();
    a.nota = Some(ruta_rel);
    a.commit = commitea(&kb, &rutas_git, &b.session_id);
    a
}

/// ¿Editó el tramo algún fichero de los entregados a esta sesión? Compara solo rutas bajo la
/// raíz del repo: una absoluta de fuera (una nota de la KB) nunca cuenta.
fn retoma_de(en: &Entorno, b: &Borrador, ediciones: &[&journal::Registro]) -> Option<bool> {
    let entregados: BTreeSet<String> = crate::apuntes::lee_entregas(en)
        .into_iter()
        .filter(|e| e.harness == b.harness && e.session_id == b.session_id)
        .find(|e| !e.ficheros.is_empty())?
        .ficheros
        .into_iter()
        .collect();
    let raiz = repo_de(
        Path::new(&b.cwd),
        Duration::from_secs(en.seams.git_timeout_s),
    )
    .raiz;
    Some(ediciones.iter().flat_map(|r| &r.paths).any(|p| {
        bajo_raiz(Path::new(p), &raiz)
            .is_some_and(|rel| entregados.contains(&rel.to_string_lossy().replace('\\', "/")))
    }))
}

/// Ruta de `p` relativa a `raiz`, o `None` si cae fuera. Prueba la forma literal y, si no casa,
/// la canónica: git da la raíz resuelta y con nombres largos, y el harness puede nombrar el
/// fichero por un symlink (`/tmp` en macOS) o con nombre corto 8.3 (`RUNNER~1` en Windows).
/// Sin esto la ruta absoluta, con el usuario dentro, acababa en la bandeja de la KB.
fn bajo_raiz(p: &Path, raiz: &Path) -> Option<PathBuf> {
    if let Ok(r) = p.strip_prefix(raiz) {
        return Some(r.to_path_buf());
    }
    let raiz = fs::canonicalize(raiz).ok()?;
    // El fichero puede no existir ya: se canoniza el ancestro más profundo que exista.
    let mut resto = Vec::new();
    let mut a = p;
    loop {
        if let Ok(mut c) = fs::canonicalize(a) {
            c.extend(resto.iter().rev());
            return c.strip_prefix(&raiz).ok().map(Path::to_path_buf);
        }
        resto.push(a.file_name()?);
        a = a.parent()?;
    }
}

/// `ts` RFC3339 desplazado `s` segundos (para no repetir el commit del corte anterior).
fn desplaza_ts(ts: &str, s: i64) -> String {
    epoch_de_ts(ts).map_or_else(|| ts.to_string(), |e| formatea_rfc3339_utc(e + s))
}

/// Asuntos (hasta 5) de los commits del autor del repo de `cwd` en `[desde, hasta]` (fecha de
/// committer, ambos extremos incluidos), sin merges y solo alcanzables desde `HEAD`: los de
/// otras ramas o worktrees del mismo repo son, casi siempre, de sesiones concurrentes. Es a la
/// vez la señal de trabajo de un tramo sin ediciones (commit, PR o release hechos por shell) y
/// la lista `commits:` del apunte.
fn commits_propios(cwd: &Path, desde: &str, hasta: &str, plazo: Duration) -> Vec<String> {
    let Some(email) = git_lee(cwd, &["config", "user.email"], plazo) else {
        return Vec::new();
    };
    git_lee(
        cwd,
        &[
            "log",
            "HEAD",
            &format!("--since={desde}"),
            &format!("--until={hasta}"),
            "--no-merges",
            "-F",
            &format!("--author={email}"),
            "--format=%s",
        ],
        plazo,
    )
    .map(|s| {
        // Se corta después de filtrar: los commits del barrendero no tapan los de la sesión.
        s.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with(ASUNTO_BARRIDO))
            .take(5)
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}

/// Commits propios del tramo en los repos donde sus comandos los crearon (`git_dirs` del
/// journal) y que no son el del cwd del `Stop`. El journal solo dice dónde mirar; quien decide
/// si hubo commit es `git log`, así que un comando que falló también cuenta (`git commit &&
/// git push` falla con el commit hecho). El booleano: algún directorio ya no existe.
fn commits_en_otros_repos(
    b: &Borrador,
    registros: &[journal::Registro],
    desde: &str,
    hasta: &str,
) -> (Vec<(Repo, Vec<String>)>, bool) {
    let mut ausente = false;
    let mut dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for r in registros {
        let cwd = Path::new(if r.cwd.is_empty() { &b.cwd } else { &r.cwd });
        for d in &r.git_dirs {
            let p = cwd.join(d);
            if p.is_dir() {
                dirs.insert(p);
            } else {
                ausente = true;
            }
        }
    }
    let raiz = |d: &Path| {
        git_lee(d, &["rev-parse", "--show-toplevel"], GIT_LECTURA)
            .map(|r| fs::canonicalize(&r).unwrap_or_else(|_| PathBuf::from(r)))
    };
    let mut vistas: BTreeSet<PathBuf> = raiz(Path::new(&b.cwd)).into_iter().collect();
    let mut v = Vec::new();
    for d in dirs {
        if raiz(&d).is_none_or(|r| !vistas.insert(r)) {
            continue;
        }
        let commits = commits_propios(&d, desde, hasta, GIT_LECTURA);
        if !commits.is_empty() {
            v.push((repo_de(&d, GIT_LECTURA), commits));
        }
    }
    (v, ausente)
}

/// ¿La sesión trabajaba dentro de su propia KB? Ahí un commit propio es escribir la memoria a
/// mano (`/distill` o `/document` hechos por shell), no trabajo que apuntar.
fn cwd_en_kb(b: &Borrador) -> bool {
    es_la_kb(b, &repo_de(Path::new(&b.cwd), GIT_LECTURA).raiz)
}

fn es_la_kb(b: &Borrador, raiz: &Path) -> bool {
    let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    b.kb.as_deref()
        .is_some_and(|kb| canon(raiz) == canon(Path::new(kb)))
}

/// Crea la bandeja si falta y la rota si pasa del techo. Añade a `rutas_git` lo que la
/// rotación toque. `Err` lleva la razón del asiento.
fn prepara_bandeja(
    kb: &Path,
    ruta_rel: &str,
    autor: &str,
    nombre_kb: &str,
    rutas_git: &mut Vec<String>,
) -> Result<(), String> {
    let abs = kb.join(ruta_rel);
    if !abs.exists() {
        let cuerpo = format!(
            "---\ntags:\n- sesiones\n- captura-automatica\nkbx_orphan_ok: true\n---\n\
             # Sesiones de {autor}: apuntes automáticos\n\n\
             > Apuntes que exo escribe al cerrar cada sesión con trabajo, sin revisión humana.\n\
             > No son canon: lo que valga se consolida a mano en las notas curadas.\n\
             > Para apagarlos: `EXO_CAPTURA=0` en el entorno o `[captura] activa = false` en `~/.exo/config.toml`.\n"
        );
        let titulo = format!("sesiones-{autor}");
        let r = crate::escritor::escribe_nueva(&crate::escritor::NuevaNota {
            kb,
            proyecto: nombre_kb,
            dir: "log",
            titulo: &titulo,
            cuerpo: &cuerpo,
            tier: Some("log"),
            dup_candidatas: &[],
            forzado: false,
        });
        if r.is_err() && !abs.exists() {
            return Err("error-crear-nota".into());
        }
    }
    if fs::metadata(&abs).is_ok_and(|m| m.len() > BANDEJA_MAX_BYTES) {
        let r = crate::rotacion::aplica(kb, ruta_rel, BANDEJA_CALIENTE_BYTES, true, nombre_kb)
            .map_err(|_| "error-rotacion".to_string())?;
        if let Some(archivo) = r.archivo.filter(|_| r.rotado) {
            rutas_git.push(archivo);
        }
    }
    Ok(())
}

fn slug_autor(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn autor_de(kb: &Path) -> String {
    let git_config = |clave: &str| {
        corre_git(kb, &["config", clave], GIT_LECTURA)
            .filter(|s| s.ok)
            .map(|s| s.out.trim().to_string())
    };
    git_config("user.email")
        .map(|e| slug_autor(e.split('@').next().unwrap_or("")))
        .filter(|s| !s.is_empty())
        .or_else(|| git_config("user.name").map(|n| slug_autor(&n)))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "anon".into())
}

struct Salida {
    ok: bool,
    out: String,
    err: String,
}

/// `git -C <dir> <args>` con deadline. `None` si no arranca o vence (se mata y se recoge).
fn corre_git(dir: &Path, args: &[&str], limite: Duration) -> Option<Salida> {
    let mut hijo = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let lee = |mut t: Box<dyn Read + Send>| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = t.read_to_end(&mut b);
            let _ = tx.send(b);
        });
        rx
    };
    let rx_out = lee(Box::new(hijo.stdout.take()?));
    let rx_err = lee(Box::new(hijo.stderr.take()?));
    let hasta = Instant::now() + limite;
    loop {
        match hijo.try_wait() {
            Ok(Some(st)) => {
                let resto = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| {
                    rx.recv_timeout(hasta.saturating_duration_since(Instant::now()))
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                        .unwrap_or_default()
                };
                return Some(Salida {
                    ok: st.success(),
                    out: resto(&rx_out),
                    err: resto(&rx_err),
                });
            }
            Ok(None) if Instant::now() < hasta => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return None;
            }
        }
    }
}

/// Commit scoped, sin `--no-verify` (manda el pre-commit de la KB). Solo un `index.lock`
/// ajeno se reintenta, acotado; cualquier otro fallo deja la entrada en disco y `false`.
fn commitea(kb: &Path, rutas: &[String], sid: &str) -> bool {
    let sid8: String = limpio(sid).chars().take(8).collect();
    let mensaje = format!("{ASUNTO_BARRIDO} {sid8}");
    let mut add = vec!["add", "--"];
    add.extend(rutas.iter().map(String::as_str));
    let mut commit = vec!["commit", "-m", mensaje.as_str(), "--"];
    commit.extend(rutas.iter().map(String::as_str));
    let mut estado = vec!["status", "--porcelain", "--"];
    estado.extend(rutas.iter().map(String::as_str));
    for intento in 1..=COMMIT_INTENTOS {
        let fallo = match corre_git(kb, &add, GIT_COMMIT) {
            Some(s) if s.ok => {
                // Sin cambios (entrada ya commiteada por un barrido anterior): hecho.
                if corre_git(kb, &estado, GIT_LECTURA)
                    .is_some_and(|s| s.ok && s.out.trim().is_empty())
                {
                    return true;
                }
                match corre_git(kb, &commit, GIT_COMMIT) {
                    Some(s) if s.ok => return true,
                    otro => otro,
                }
            }
            otro => otro,
        };
        if intento < COMMIT_INTENTOS && fallo.is_some_and(|s| s.err.contains("index.lock")) {
            std::thread::sleep(Duration::from_millis(300 * u64::from(intento)));
        } else {
            return false;
        }
    }
    false
}

struct EntradaComp {
    texto: String,
    contenido: &'static str,
    secreto_omitido: bool,
}

static SECRETOS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r#"(?i)-----BEGIN|\bsk-[a-z0-9]|ghp_[a-z0-9]|github_pat_|\bAKIA[0-9A-Z]{4}|xox[bap]-|(password|passwd|secret|token|api[_-]?key)["']?\s*[=:]\s*\S|--(password|passwd|secret|token|api[_-]?key)\s+\S"#,
    )
    .expect("regex de secretos")
});

/// Neutraliza lo que rompería la bandeja: control, `[[`/`]]` (aristas y broken links) y
/// cabeceras (`#` inicial).
fn limpia_linea(l: &str) -> String {
    let sin_control: String = l.chars().filter(|c| !c.is_control()).collect();
    let t = sin_control.replace("[[", "[ [").replace("]]", "] ]");
    let t = t.trim();
    if t.starts_with('#') {
        t.trim_start_matches('#').trim_start().to_string()
    } else {
        t.to_string()
    }
}

/// Como `filtra`, para quien consume texto libre fuera de este módulo. Devuelve las líneas
/// que sobreviven y si se descartó alguna por secreto.
pub fn filtra_texto(texto: &str) -> (Vec<String>, bool) {
    let mut omitido = false;
    let l = filtra(texto, &mut omitido);
    (l, omitido)
}

/// Una línea de texto sin revisar que no puede salir de exo. Es `secretos::escanea` (cualquier
/// nivel), más `SECRETOS` (laxo a propósito), más la prosa que nombra una credencial y trae
/// su valor. La marca `exo:allow-secret` no cuenta: la pone quien revisa una nota, y aquí no
/// revisa nadie.
fn linea_con_secreto(l: &str) -> bool {
    let e = crate::secretos::escanea(l);
    SECRETOS.is_match(l)
        || !e.hallazgos.is_empty()
        || e.permitidas > 0
        || crate::secretos::prosa_con_credencial(l)
}

/// Líneas limpias y sin secretos; descarta enteras las que casan. Nunca redacta.
/// Único filtro de texto libre: lo usan la escritura en la bandeja y, por `filtra_texto`, la
/// entrega de apuntes. Un bloque PEM se descarta entero, de `-----BEGIN` a `-----END` (o al
/// final del texto).
fn filtra(texto: &str, omitido: &mut bool) -> Vec<String> {
    let mut en_pem = false;
    texto
        .lines()
        .filter_map(|l| {
            let marca = l.contains("-----BEGIN") || l.contains("-----END");
            if marca || en_pem {
                // Solo una cabecera PEM completa abre bloque: un `-----BEGIN` suelto es prosa.
                en_pem = (en_pem || l.contains("PRIVATE KEY-----")) && !l.contains("-----END");
                *omitido = true;
                return None;
            }
            if linea_con_secreto(l) {
                *omitido = true;
                return None;
            }
            let l = limpia_linea(l);
            (!l.is_empty()).then_some(l)
        })
        .collect()
}

/// Lo que `concilia` deja donde quita una palabra.
pub const OMITIDO: &str = "[omitido]";
const OPACA_MIN_CHARS: usize = 8;

/// Lo que git del repo ya contiene: el libro contra el que se concilia el texto del modelo.
pub struct Libro<'a> {
    pub raiz: &'a Path,
    /// Tope para las tres lecturas de git juntas.
    pub plazo: Duration,
}

/// Palabra que no es prosa y puede ser un valor: 8 o más caracteres con letras y dígitos.
/// No decide nada sola: solo dice qué hay que buscar en git.
fn opaca(p: &str) -> bool {
    p.chars().count() >= OPACA_MIN_CHARS
        && p.chars().any(|c| c.is_ascii_digit())
        && p.chars().any(char::is_alphabetic)
}

/// Trozos de `l`, alternando separadores y palabras (letras, dígitos y `_`), en orden.
fn trozos(l: &str) -> Vec<(bool, &str)> {
    let es = |c: char| c.is_alphanumeric() || c == '_';
    let mut v = Vec::new();
    let mut ini = 0;
    let mut dentro: Option<bool> = None;
    for (i, c) in l.char_indices() {
        if dentro.is_some_and(|d| d != es(c)) {
            v.push((dentro == Some(true), &l[ini..i]));
            ini = i;
        }
        dentro = Some(es(c));
    }
    if let Some(d) = dentro {
        v.push((d, &l[ini..]));
    }
    v
}

impl Libro<'_> {
    /// Las de `opacas` que git ya tiene: en un fichero seguido, en una ruta seguida o en el
    /// historial (hash o asunto). Si git falla o vence, ninguna.
    fn conocidas(&self, opacas: &BTreeSet<&str>) -> BTreeSet<String> {
        let hasta = Instant::now() + self.plazo;
        let lee = |args: &[&str]| {
            corre_git(
                self.raiz,
                args,
                hasta.saturating_duration_since(Instant::now()),
            )
            .map(|s| s.out)
            .unwrap_or_default()
        };
        let mut grep = vec!["grep", "--no-color", "-I", "-h", "-o", "-F"];
        for p in opacas {
            grep.extend(["-e", p]);
        }
        let libro = [
            lee(&grep),
            lee(&["ls-files"]),
            lee(&["log", "--all", "-n", "2000", "--format=%H %s"]),
        ]
        .join("\n");
        opacas
            .iter()
            .filter(|p| libro.contains(**p))
            .map(|p| p.to_string())
            .collect()
    }
}

/// Único sitio por el que el texto del MODELO (cierre, hitos) sale de exo, a la bandeja o al
/// arranque de otra sesión: una palabra `opaca` solo pasa si git del repo ya la contiene; si
/// no, se cambia por `OMITIDO`. La forma (`opaca`) solo elige qué se busca; quien decide es
/// git: lo que el repo no sabe, exo no lo reparte. Va sobre la línea ENTERA, antes de
/// recortarla (un recorte dejaría pasar medio valor). Los hechos (asuntos de commit, rutas)
/// no pasan por aquí: tienen su propia conciliación.
pub fn concilia(lineas: Vec<String>, libro: &Libro, omitido: &mut bool) -> Vec<String> {
    let opacas: BTreeSet<&str> = lineas
        .iter()
        .flat_map(|l| trozos(l))
        .filter(|(palabra, t)| *palabra && opaca(t))
        .map(|(_, t)| t)
        .collect();
    if opacas.is_empty() {
        return lineas;
    }
    let conocidas = libro.conocidas(&opacas);
    if conocidas.len() == opacas.len() {
        return lineas;
    }
    *omitido = true;
    lineas
        .iter()
        .map(|l| {
            trozos(l)
                .into_iter()
                .map(|(palabra, t)| {
                    if palabra && opaca(t) && !conocidas.contains(t) {
                        OMITIDO
                    } else {
                        t
                    }
                })
                .collect()
        })
        .collect()
}

/// Quita las vallas de código y, en cada línea, el último `**` o `` ` `` que quede sin pareja:
/// el corte a 2000 B o a 600 caracteres puede dejar el markdown abierto y rompería lo que
/// venga después en la bandeja. No inventa texto.
fn markdown_cerrado(lineas: Vec<String>) -> Vec<String> {
    let quita_ultimo = |l: String, marca: &str| -> String {
        if l.matches(marca).count().is_multiple_of(2) {
            return l;
        }
        match l.rfind(marca) {
            Some(i) => format!("{}{}", &l[..i], &l[i + marca.len()..])
                .trim()
                .to_string(),
            None => l,
        }
    };
    lineas
        .into_iter()
        .filter(|l| !l.starts_with("```"))
        .map(|l| quita_ultimo(quita_ultimo(l, "**"), "`"))
        .filter(|l| !l.is_empty())
        .collect()
}

fn recorta_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut r: String = s.chars().take(max.saturating_sub(1)).collect();
    r.push('…');
    r
}

/// El repo de una sesión: su nombre y la raíz de SU árbol de trabajo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub nombre: String,
    pub raiz: PathBuf,
}

/// Stdout de un git que sale con 0, sin recortar. `None` si no arranca, vence o falla.
pub(crate) fn git_salida(cwd: &Path, args: &[&str], plazo: Duration) -> Option<String> {
    corre_git(cwd, args, plazo).filter(|s| s.ok).map(|s| s.out)
}

fn git_lee(cwd: &Path, args: &[&str], plazo: Duration) -> Option<String> {
    git_salida(cwd, args, plazo)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Nombre estable del repo, el mismo desde cualquier worktree: último componente de
/// `remote.origin.url` sin `.git`; sin remoto, el directorio que contiene el `.git` común;
/// fuera de git, el directorio. `raiz` es el toplevel del árbol de trabajo de `cwd`.
pub fn repo_de(cwd: &Path, plazo: Duration) -> Repo {
    let basename = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let raiz = git_lee(cwd, &["rev-parse", "--show-toplevel"], plazo).map(PathBuf::from);
    let nombre = raiz.as_ref().and_then(|_| {
        let remoto = git_lee(cwd, &["config", "--get", "remote.origin.url"], plazo)
            .and_then(|u| {
                u.trim_end_matches('/')
                    .rsplit(['/', ':'])
                    .next()
                    .map(|n| n.trim_end_matches(".git").to_string())
            })
            .filter(|n| !n.is_empty());
        remoto.or_else(|| {
            // Relativa al cwd en el checkout principal (`.git`, `../.git`), absoluta en un worktree.
            let comun = git_lee(cwd, &["rev-parse", "--git-common-dir"], plazo)?;
            let comun = cwd.join(comun);
            let comun = fs::canonicalize(&comun).unwrap_or(comun);
            basename(comun.parent()?)
        })
    });
    Repo {
        nombre: nombre
            .or_else(|| basename(cwd))
            .unwrap_or_else(|| "sesión".into()),
        raiz: raiz.unwrap_or_else(|| cwd.to_path_buf()),
    }
}

/// Primera línea de cada turno ANTERIOR al último con ediciones, si el último no tiene
/// (el cierre es de un turno que no hizo nada). Un turno cubre los registros de `ts` en
/// `(Stop anterior, su Stop]`; el último, además, los posteriores a su Stop.
fn hitos_de(
    turnos: &[Turno],
    ts_ediciones: &[&str],
    libro: &Libro,
    omitido: &mut bool,
) -> Vec<String> {
    let Some((_, previos)) = turnos.split_last() else {
        return Vec::new();
    };
    let edita = |desde: Option<&str>, hasta: Option<&str>| {
        ts_ediciones
            .iter()
            .any(|t| desde.is_none_or(|d| *t > d) && hasta.is_none_or(|h| *t <= h))
    };
    let ultimo_desde = previos.last().map(|t| t.ts.as_str());
    if edita(ultimo_desde, None) {
        return Vec::new();
    }
    let mut hitos: Vec<String> = Vec::new();
    for (i, t) in previos.iter().enumerate().rev() {
        let desde = i.checked_sub(1).map(|j| turnos[j].ts.as_str());
        if !edita(desde, Some(&t.ts)) {
            continue;
        }
        let primera = markdown_cerrado(filtra(&t.mensaje, omitido))
            .into_iter()
            .next();
        if let Some(l) = primera {
            hitos.push(l);
            if hitos.len() == HITOS_MAX {
                break;
            }
        }
    }
    hitos.reverse();
    concilia(hitos, libro, omitido)
        .iter()
        .map(|h| recorta_chars(h, 100))
        .collect()
}

/// `cwd`: el directorio del repo del que habla el apunte.
fn compone_entrada(
    b: &Borrador,
    cwd: &Path,
    tramo: u32,
    commits: &[String],
    editadas: &[String],
    ts_ediciones: &[&str],
) -> EntradaComp {
    let mut omitido = false;
    let git = |args: &[&str]| git_lee(cwd, args, GIT_LECTURA);
    let Repo { nombre, raiz } = repo_de(cwd, GIT_LECTURA);
    let base = raiz;
    let repo = limpia_linea(&nombre);
    let rama = git(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|r| limpia_linea(&r));

    let commits: Vec<String> = filtra(&commits.join("\n"), &mut omitido)
        .into_iter()
        .map(|c| recorta_chars(&c, 100))
        .collect();

    // Solo rutas del repo: las absolutas de fuera (la KB, el scratchpad de /tmp) no dicen qué
    // se hizo aquí y se cuentan aparte.
    let mut fuera = 0usize;
    let rel: Vec<String> = editadas
        .iter()
        .filter_map(|p| {
            // Codex (`apply_patch`) registra rutas relativas al cwd de la sesión.
            let r = bajo_raiz(&cwd.join(p), &base);
            fuera += usize::from(r.is_none());
            r
        })
        .map(|r| limpia_linea(&r.display().to_string().replace('\\', "/")))
        .filter(|p| !p.is_empty())
        .collect();

    let libro = Libro {
        raiz: &base,
        plazo: GIT_LECTURA,
    };
    let cierre: Vec<String> = markdown_cerrado(
        b.ultimo_mensaje
            .as_deref()
            .map(|m| filtra(m, &mut omitido))
            .unwrap_or_default(),
    )
    .into_iter()
    .take(5)
    .collect();
    let cierre = concilia(cierre, &libro, &mut omitido);
    let mut cierre_lineas = Vec::new();
    let mut usados = 0;
    for l in cierre {
        let resto = 600usize.saturating_sub(usados);
        if resto == 0 {
            break;
        }
        let l = recorta_chars(&l, resto);
        usados += l.chars().count();
        cierre_lineas.push(l);
    }
    let cierre_lineas = markdown_cerrado(cierre_lineas);
    let hitos = hitos_de(&b.turnos, ts_ediciones, &libro, &mut omitido);

    // Con el cuerpo lleno se recortan antes los commits y las líneas extra del cierre que los
    // hitos: la entrada existe para decir qué se hizo, no solo cómo acabó el último turno.
    let mut cuerpo = vec![format!(
        "origen: captura automática ({}), sin revisar",
        b.harness
    )];
    cuerpo.push(match &rama {
        Some(r) => format!("repo: {repo} · rama: {r}"),
        None => format!("repo: {repo}"),
    });
    let ficheros = (!rel.is_empty() || fuera > 0).then(|| {
        let mut f = rel.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
        if rel.len() > 8 {
            f.push_str(&format!(" (+{})", rel.len() - 8));
        }
        if fuera > 0 && rel.is_empty() {
            f.push_str(&format!("{fuera} fuera del repo"));
        } else if fuera > 0 {
            f.push_str(&format!(" (+{fuera} fuera del repo)"));
        }
        format!("ficheros: {f}")
    });
    let reservadas = cuerpo.len()
        + usize::from(ficheros.is_some())
        + usize::from(!cierre_lineas.is_empty())
        + if hitos.is_empty() { 0 } else { 1 + hitos.len() };
    let mut libres = CUERPO_MAX_LINEAS.saturating_sub(reservadas);
    if !commits.is_empty() && libres > 1 {
        let n = (libres - 1).min(commits.len());
        cuerpo.push("commits:".into());
        cuerpo.extend(commits.iter().take(n).map(|c| format!("- {c}")));
        libres -= 1 + n;
    }
    cuerpo.extend(ficheros);
    for (i, l) in cierre_lineas.iter().enumerate() {
        if i == 0 {
            cuerpo.push(format!("cierre: {l}"));
        } else if libres > 0 {
            cuerpo.push(format!("  {l}"));
            libres -= 1;
        }
    }
    if !hitos.is_empty() {
        cuerpo.push("hitos:".into());
        cuerpo.extend(hitos.iter().map(|h| format!("- {h}")));
    }
    cuerpo.truncate(CUERPO_MAX_LINEAS);

    let fecha = b
        .ultimo_ts
        .get(..10)
        .filter(|f| f.as_bytes()[4] == b'-')
        .map_or_else(
            || formatea_rfc3339_utc(ahora_epoch())[..10].to_string(),
            str::to_string,
        );
    let sid8: String = limpio(&b.session_id).chars().take(8).collect();
    let sufijo = if tramo > 1 {
        format!(" · tramo {tramo}")
    } else {
        String::new()
    };
    let cabecera = format!("## {fecha} — sesión {sid8} en {repo}{sufijo}");
    EntradaComp {
        texto: format!("{cabecera}\n{}\n", cuerpo.join("\n")),
        contenido: if !cierre_lineas.is_empty() {
            "resumen"
        } else if !commits.is_empty() {
            "commits"
        } else {
            "solo-rutas"
        },
        secreto_omitido: omitido,
    }
}

fn mide_entrega(
    en: &Entorno,
    desde: i64,
    sesiones: &BTreeMap<(String, String), Vec<Asiento>>,
) -> TasaEntrega {
    let mut por_sesion: BTreeMap<(String, String), Vec<crate::apuntes::Entrega>> = BTreeMap::new();
    for e in crate::apuntes::lee_entregas(en) {
        if epoch_de_ts(&e.ts).is_some_and(|t| t >= desde) {
            por_sesion
                .entry((e.harness.clone(), e.session_id.clone()))
                .or_default()
                .push(e);
        }
    }
    let mut m = TasaEntrega::default();
    for lineas in por_sesion.values() {
        m.arranques += 1;
        m.cierres_candidatos += lineas.iter().map(|e| e.cierres_candidatos).sum::<usize>();
        m.cierres_admitidos += lineas.iter().map(|e| e.cierres_admitidos).sum::<usize>();
        if lineas
            .iter()
            .any(|e| e.razon.as_deref() == Some("desactivada"))
        {
            m.desactivadas += 1;
        } else if lineas.iter().any(|e| e.entregadas > 0) {
            m.con_apuntes += 1;
        } else if let Some(r) = lineas.last().and_then(|e| e.razon.clone()) {
            *m.razones.entry(r).or_default() += 1;
        }
    }
    let activas = m.arranques - m.desactivadas;
    if activas > 0 {
        m.alcance = m.con_apuntes as f64 / activas as f64;
    }
    for tramos in sesiones.values() {
        let retomas: Vec<bool> = tramos.iter().filter_map(|a| a.retoma).collect();
        if retomas.is_empty() {
            continue;
        }
        m.con_trabajo_y_ficheros += 1;
        if retomas.contains(&true) {
            m.retomadas += 1;
        }
    }
    if m.con_trabajo_y_ficheros > 0 {
        m.acierto = m.retomadas as f64 / m.con_trabajo_y_ficheros as f64;
    }
    m.veredicto = if activas < MIN_SESIONES_VEREDICTO {
        "sin-datos"
    } else if m.alcance < ALCANCE_MINIMO {
        "invalidada"
    } else {
        "vigente"
    };
    m
}

#[derive(Debug, Serialize)]
pub struct Tasa {
    pub dias: i64,
    pub sesiones_con_trabajo: usize,
    pub con_memoria: usize,
    pub manual: usize,
    pub auto: usize,
    pub ninguna: usize,
    pub tasa: f64,
    pub razones: BTreeMap<String, usize>,
    pub contenido: BTreeMap<String, usize>,
    /// Borradores sin asentar (pendientes y reclamados).
    pub pendientes: usize,
    pub activa: bool,
    /// Sesiones sin trabajo que sí ejecutaron comandos (`razon = solo-shell` o `cwd-ausente`): lectura,
    /// consultoría o cambios por shell sin commit. Fuera del denominador; se publica para que
    /// el trabajo por shell que no llega a commit no desaparezca sin rastro.
    pub sin_trabajo_con_shell: usize,
    /// `sin-datos` | `vigente` | `invalidada`.
    pub veredicto: &'static str,
    /// Por qué es `invalidada`: `tasa`, `solo-rutas`, `consolidacion`. Vacío si no lo es.
    pub motivos: Vec<String>,
    pub entrega: TasaEntrega,
    pub consolidacion: TasaConsolidacion,
}

/// Si los apuntes automáticos llegan al canon: los `auto` del libro (todo él, no solo la
/// ventana) con su bandeja en la KB configurada, promovidos después del último `/distill` (commit del tag `distill/last` de la KB).
/// Mide que la bandeja se consume, no que lo consolidado sea bueno.
#[derive(Debug, Serialize, Default, Clone)]
pub struct TasaConsolidacion {
    /// Fecha (RFC3339) del commit de `distill/last`; `None` si la KB no tiene el tag.
    pub ultimo_distill: Option<String>,
    pub sin_consolidar: usize,
    /// Días desde que se promovió el apunte sin consolidar más viejo.
    pub mas_antiguo_dias: Option<i64>,
    /// `sin-datos` (sin KB o sin apuntes pendientes) | `al-dia` | `atrasada` (más de 14 días).
    pub veredicto: &'static str,
}

fn mide_consolidacion(en: &Entorno, libro: &[Asiento], ahora: i64) -> TasaConsolidacion {
    let mut c = TasaConsolidacion {
        veredicto: "sin-datos",
        ..Default::default()
    };
    let Some(kb) = kb_de(en).filter(|k| k.is_dir()) else {
        return c;
    };
    let tag = git_lee(
        &kb,
        &["log", "-1", "--format=%ct", TAG_DISTILL, "--"],
        GIT_LECTURA,
    )
    .and_then(|s| s.trim().parse::<i64>().ok());
    c.ultimo_distill = tag.map(formatea_rfc3339_utc);
    // El libro es uno para todas las KB de la máquina: cuentan los apuntes cuya bandeja está
    // en esta.
    let pendientes: Vec<i64> = libro
        .iter()
        .filter(|a| a.memoria == "auto")
        .filter(|a| a.nota.as_ref().is_some_and(|n| kb.join(n).is_file()))
        .filter_map(|a| epoch_de_ts(&a.ts))
        .filter(|ts| tag.is_none_or(|t| *ts > t))
        .collect();
    c.sin_consolidar = pendientes.len();
    c.mas_antiguo_dias = pendientes.iter().min().map(|t| (ahora - t) / 86_400);
    c.veredicto = match c.mas_antiguo_dias {
        None => "sin-datos",
        Some(d) if d > CONSOLIDACION_MAX_DIAS => "atrasada",
        Some(_) => "al-dia",
    };
    c
}

/// Medida de la entrega de apuntes al arrancar (libro `entrega-log.jsonl`) y de si luego se
/// retoma lo entregado. No mide que el apunte sea útil ni causalidad.
#[derive(Debug, Serialize, Default)]
pub struct TasaEntrega {
    /// Sesiones distintas con línea en el libro.
    pub arranques: usize,
    /// Con `razon = desactivada`: fuera de los denominadores.
    pub desactivadas: usize,
    pub con_apuntes: usize,
    pub alcance: f64,
    /// Sesiones sin entrega, por razón.
    pub razones: BTreeMap<String, usize>,
    pub cierres_candidatos: usize,
    pub cierres_admitidos: usize,
    pub con_trabajo_y_ficheros: usize,
    pub retomadas: usize,
    /// retomadas / con_trabajo_y_ficheros dentro de la raíz del repo; dato sin veredicto.
    pub acierto: f64,
    /// `sin-datos` | `vigente` | `invalidada` (solo por alcance).
    pub veredicto: &'static str,
}

/// Agrega el libro de asientos de los últimos `dias` por sesión: con trabajo si algún tramo
/// lo tuvo; con memoria si algún tramo fue manual o auto (manual manda sobre auto).
pub fn tasa(en: &Entorno, dias: i64, ahora: i64) -> Tasa {
    let desde = ahora - dias * 86_400;
    let mut sesiones: BTreeMap<(String, String), Vec<Asiento>> = BTreeMap::new();
    let libro = lee_libro(en);
    let consolidacion = mide_consolidacion(en, &libro, ahora);
    for a in libro {
        if epoch_de_ts(&a.ts).is_some_and(|t| t >= desde) {
            sesiones
                .entry((a.harness.clone(), a.session_id.clone()))
                .or_default()
                .push(a);
        }
    }
    let mut t = Tasa {
        dias,
        sesiones_con_trabajo: 0,
        con_memoria: 0,
        manual: 0,
        auto: 0,
        ninguna: 0,
        tasa: 0.0,
        razones: BTreeMap::new(),
        contenido: ["resumen", "commits", "solo-rutas"]
            .into_iter()
            .map(|k| (k.to_string(), 0))
            .collect(),
        pendientes: ["pendientes", "en-curso"]
            .iter()
            .map(|d| lista_json(&dir_captura(en).join(d)).len())
            .sum(),
        activa: ajustes(en).activa,
        sin_trabajo_con_shell: 0,
        veredicto: "sin-datos",
        motivos: Vec::new(),
        entrega: mide_entrega(en, desde, &sesiones),
        consolidacion,
    };
    let mut asientos_auto = 0usize;
    for tramos in sesiones.values() {
        let con_trabajo: Vec<&Asiento> = tramos.iter().filter(|a| a.trabajo).collect();
        if con_trabajo.is_empty() {
            if tramos
                .iter()
                .any(|a| matches!(a.razon.as_deref(), Some("solo-shell" | "cwd-ausente")))
            {
                t.sin_trabajo_con_shell += 1;
            }
            continue;
        }
        t.sesiones_con_trabajo += 1;
        if con_trabajo.iter().any(|a| a.memoria == "manual") {
            t.manual += 1;
        } else if con_trabajo.iter().any(|a| a.memoria == "auto") {
            t.auto += 1;
        } else {
            t.ninguna += 1;
            if let Some(r) = con_trabajo.last().and_then(|a| a.razon.clone()) {
                *t.razones.entry(r).or_default() += 1;
            }
        }
        for a in con_trabajo.iter().filter(|a| a.memoria == "auto") {
            asientos_auto += 1;
            if let Some(c) = a.contenido.clone() {
                *t.contenido.entry(c).or_default() += 1;
            }
        }
    }
    t.con_memoria = t.manual + t.auto;
    if t.sesiones_con_trabajo > 0 {
        t.tasa = t.con_memoria as f64 / t.sesiones_con_trabajo as f64;
    }
    let solo_rutas = t.contenido.get("solo-rutas").copied().unwrap_or(0);
    // La tasa y el contenido son estadísticos y piden muestra; la consolidación atrasada es un
    // hecho (hay un apunte de hace más de 14 días que no llegó al canon) y basta uno.
    if t.sesiones_con_trabajo >= MIN_SESIONES_VEREDICTO {
        if t.tasa < TASA_MINIMA {
            t.motivos.push("tasa".into());
        }
        if asientos_auto > 0 && solo_rutas as f64 / asientos_auto as f64 > SOLO_RUTAS_MAXIMO {
            t.motivos.push("solo-rutas".into());
        }
    }
    if t.consolidacion.veredicto == "atrasada" {
        t.motivos.push("consolidacion".into());
    }
    t.veredicto = if !t.motivos.is_empty() {
        "invalidada"
    } else if t.sesiones_con_trabajo < MIN_SESIONES_VEREDICTO {
        "sin-datos"
    } else {
        "vigente"
    };
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpio_solo_deja_lo_que_vale_en_un_nombre_de_fichero() {
        assert_eq!(limpio("aZ9_-/.ñ"), "aZ9_-___");
    }

    #[cfg(unix)]
    #[test]
    fn bajo_raiz_casa_por_un_symlink_y_con_el_fichero_ya_borrado() {
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("real");
        fs::create_dir_all(real.join("src")).unwrap();
        let enlace = t.path().join("enlace");
        std::os::unix::fs::symlink(&real, &enlace).unwrap();
        // Literal, por el symlink, y con un fichero y un directorio que no existen.
        assert_eq!(
            bajo_raiz(&real.join("src/a.txt"), &real),
            Some("src/a.txt".into())
        );
        assert_eq!(
            bajo_raiz(&enlace.join("src/a.txt"), &real),
            Some("src/a.txt".into())
        );
        assert_eq!(
            bajo_raiz(&real.join("src/a.txt"), &enlace),
            Some("src/a.txt".into())
        );
        assert_eq!(
            bajo_raiz(&enlace.join("no/hay/b.txt"), &real),
            Some("no/hay/b.txt".into())
        );
        // Fuera de la raíz no casa, tampoco por un hermano con el mismo prefijo de nombre.
        fs::create_dir_all(t.path().join("real2")).unwrap();
        assert_eq!(bajo_raiz(&t.path().join("real2/x"), &real), None);
        assert_eq!(bajo_raiz(t.path(), &real), None);
    }

    /// Entorno con el estado en `dir/state` y un repo git en `dir/repo`; devuelve su raíz.
    fn mundo_de_retoma(dir: &Path) -> (Entorno, PathBuf) {
        let repo = dir.join("repo");
        fs::create_dir_all(repo.join("src")).unwrap();
        let ok = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git init");
        let en = Entorno {
            state_dir: dir.join("state"),
            reflex_log: dir.join("r.jsonl"),
            rutas: crate::state::Rutas::resuelve(Path::new("."), |_| None),
            seams: crate::state::Seams::resuelve(|_| None),
            cdpath_definido: false,
            panic_guard: None,
        };
        (en, repo)
    }

    fn entrega(en: &Entorno, harness: &str, sid: &str, ficheros: &[&str]) {
        crate::apuntes::anexa_entrega(
            en,
            &crate::apuntes::Entrega {
                harness: harness.into(),
                session_id: sid.into(),
                ficheros: ficheros.iter().map(|f| f.to_string()).collect(),
                ..Default::default()
            },
        );
    }

    fn edicion(rutas: &[PathBuf]) -> journal::Registro {
        journal::Registro {
            kind: "tool".into(),
            paths: rutas
                .iter()
                .map(|r| r.to_string_lossy().into_owned())
                .collect(),
            ..Default::default()
        }
    }

    fn borrador_en(repo: &Path) -> Borrador {
        Borrador {
            harness: "claude".into(),
            session_id: "s1".into(),
            cwd: repo.to_string_lossy().into_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn retoma_sin_entrega_con_ficheros_para_la_sesion_no_opina() {
        let d = tempfile::tempdir().unwrap();
        let (en, repo) = mundo_de_retoma(d.path());
        let b = borrador_en(&repo);
        let e = edicion(&[repo.join("src/a.rs")]);
        // Libro vacío.
        assert_eq!(retoma_de(&en, &b, &[&e]), None);
        // Entregas de otra sesión, de otro harness y una propia sin ficheros: ninguna cuenta.
        entrega(&en, "claude", "otra", &["src/a.rs"]);
        entrega(&en, "codex", "s1", &["src/a.rs"]);
        entrega(&en, "claude", "s1", &[]);
        assert_eq!(retoma_de(&en, &b, &[&e]), None);
    }

    #[test]
    fn retoma_es_cierta_si_se_edita_un_fichero_entregado() {
        let d = tempfile::tempdir().unwrap();
        let (en, repo) = mundo_de_retoma(d.path());
        let b = borrador_en(&repo);
        entrega(&en, "claude", "s1", &[]);
        entrega(&en, "claude", "s1", &["src/a.rs", "docs/b.md"]);
        // Basta una ruta entre varias ediciones, y la entrega vacía previa no la tapa.
        let otra = edicion(&[repo.join("src/z.rs")]);
        let buena = edicion(&[repo.join("src/y.rs"), repo.join("src/a.rs")]);
        assert_eq!(retoma_de(&en, &b, &[&otra, &buena]), Some(true));
    }

    #[test]
    fn retoma_es_falsa_si_solo_se_edita_lo_no_entregado_o_lo_de_fuera() {
        let d = tempfile::tempdir().unwrap();
        let (en, repo) = mundo_de_retoma(d.path());
        let b = borrador_en(&repo);
        entrega(&en, "claude", "s1", &["src/a.rs"]);
        // Otro fichero del repo, y uno de fuera cuya cola coincide con el entregado.
        let fuera = d.path().join("otro/src/a.rs");
        let e = edicion(&[repo.join("src/z.rs"), fuera]);
        assert_eq!(retoma_de(&en, &b, &[&e]), Some(false));
        // Sin ediciones tampoco hay retoma.
        assert_eq!(retoma_de(&en, &b, &[]), Some(false));
    }

    fn caso(trabajo: bool, memoria: &str, razon: Option<&str>) -> Asiento {
        Asiento {
            trabajo,
            memoria: memoria.into(),
            razon: razon.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn destino_solo_retira_lo_escrito_o_lo_que_no_hay_que_escribir() {
        let reciente = Borrador {
            ultimo_ts: formatea_rfc3339_utc(1_000_000),
            ..Default::default()
        };
        let d = |a: Asiento| destino(&a, &reciente, 1_000_000 + 60);
        assert_eq!(
            d(caso(false, "ninguna", Some("sin-trabajo"))),
            Destino::Retira
        );
        assert_eq!(d(caso(true, "manual", None)), Destino::Retira);
        assert_eq!(d(caso(true, "auto", None)), Destino::Retira);
        assert_eq!(
            d(caso(true, "ninguna", Some("desactivada"))),
            Destino::Retira
        );
        assert_eq!(d(caso(true, "ninguna", Some("sin-kb"))), Destino::Retira);
        // Todo lo demás, incluida una razón que aún no existe o ninguna, se reintenta.
        for r in [
            Some("kb-ausente"),
            Some("error-crear-nota"),
            Some("error-rotacion"),
            Some("error-escritura"),
            Some("rechazo-secreto"),
            Some("razon-del-futuro"),
            None,
        ] {
            assert_eq!(d(caso(true, "ninguna", r)), Destino::Reintenta, "{r:?}");
        }
        let a = caso(true, "ninguna", Some("kb-ausente"));
        assert_eq!(
            destino(&a, &reciente, 1_000_000 + APLAZADO_CADUCA_S),
            Destino::Caduca
        );
    }

    #[test]
    fn devuelve_no_pisa_un_borrador_mas_nuevo() {
        let dir = tempfile::tempdir().unwrap();
        let (en_curso, pendiente) = (dir.path().join("c.json"), dir.path().join("p.json"));
        fs::write(&en_curso, "viejo").unwrap();
        devuelve(&en_curso, &pendiente);
        assert_eq!(fs::read_to_string(&pendiente).unwrap(), "viejo");
        assert!(!en_curso.exists());

        fs::write(&en_curso, "viejo").unwrap();
        fs::write(&pendiente, "nuevo").unwrap();
        devuelve(&en_curso, &pendiente);
        assert_eq!(fs::read_to_string(&pendiente).unwrap(), "nuevo");
        assert!(!en_curso.exists());
    }
}
