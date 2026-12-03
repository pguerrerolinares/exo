//! Mapa de la KB: una línea por nota `tier: core|stable` fuera de `archive/`,
//! para que el agente sepa **qué** hay antes de decidir si busca (spec
//! kb-uso-forzado §3.1).
//!
//! Lee los `.md` con el walker y el escáner de frontmatter, sin índice ni
//! embeddings: SessionStart tiene 10 s y no puede cargar el modelo.

use crate::frontmatter;
use crate::walker::walk_notas;
use anyhow::Result;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

pub const ENCABEZADO: &str = "## Mapa de la KB";

/// Default de `mapa_cap` (B): precedencia `EXO_MAPA_CAP` > `[uso].mapa_cap` > este.
pub const MAPA_CAP_DEFECTO: usize = 6500;

/// Cap efectivo: `EXO_MAPA_CAP` (ya parseado) > `[uso].mapa_cap` > default.
pub fn cap_efectivo(env: Option<usize>, uso: &crate::config::Uso) -> usize {
    env.or(uso.mapa_cap).unwrap_or(MAPA_CAP_DEFECTO)
}

/// Siempre bajo el encabezado: el gancho resume, no sustituye a la nota.
pub const AVISO_INDICE: &str = "Es un índice, no el contenido: antes de afirmar algo de una nota, ábrela o lanza `exo search`.";

const NOTA_RUTA: &str =
    "Ruta = `<carpeta>/<título>.md` salvo que se indique otra; ábrela con Read.";

/// Largo máximo del gancho antes de aplicar el cap.
const GANCHO_MAX: usize = 90;

/// Tope de lectura por nota: frontmatter y arranque del cuerpo, nunca el fichero entero.
const CABECERA_MAX: u64 = 8192;
const LINEAS_CUERPO: usize = 30;

#[derive(Debug, PartialEq, Eq)]
pub struct Mapa {
    pub bloque: String,
    /// Notas del mapa (todas las elegibles, entren o no en el cap).
    pub notas: usize,
    /// Hubo recorte de ganchos por debajo de `GANCHO_MAX` u omisión de notas.
    pub truncado: bool,
    /// Notas ilegibles que se saltaron al construirlo.
    pub saltadas: usize,
}

/// Por qué no hay mapa aunque se pidiera.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Omitido {
    SinNotas,
    CapDiminuto,
}

impl Omitido {
    pub fn motivo(self) -> &'static str {
        match self {
            Omitido::SinNotas => "sin-notas",
            Omitido::CapDiminuto => "cap-diminuto",
        }
    }
}

struct Entrada {
    carpeta: String,
    titulo: String,
    gancho: String,
    ruta: String,
}

impl Entrada {
    /// La ruta es exactamente `<carpeta del grupo>/<título>.md`: se omite en la línea.
    fn ruta_implicita(&self) -> bool {
        let carpeta = self.carpeta.strip_prefix("./").unwrap_or(&self.carpeta);
        self.ruta == format!("{carpeta}{}.md", self.titulo)
    }

    /// Qué sobrevive primero cuando el cap obliga a omitir notas.
    fn prioridad(&self) -> u8 {
        match self.carpeta.as_str() {
            "core/" => 0,
            "projects/" => 1,
            "learnings/" => 2,
            _ => 3,
        }
    }
}

fn elegible(contenido: &str) -> bool {
    matches!(frontmatter::tier(contenido).as_str(), "core" | "stable")
}

/// Cabecera de una nota elegible (`tier: core|stable`): frontmatter y las primeras
/// líneas del cuerpo, con tope. Una `tier: log` o sin frontmatter se descarta en
/// cuanto se cierra la cabecera, sin leer más. Lectura lossy, como `walker::lee_nota`.
fn lee_cabecera(ruta: &Path) -> std::io::Result<Option<String>> {
    let mut r = BufReader::new(File::open(ruta)?.take(CABECERA_MAX));
    let mut txt = String::new();
    let mut buf = vec![];
    let (mut linea, mut cerrado, mut cuerpo) = (0usize, false, 0usize);
    loop {
        buf.clear();
        if r.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let l = String::from_utf8_lossy(&buf);
        txt.push_str(&l);
        linea += 1;
        let delim = frontmatter::es_delimitador(l.trim_end_matches('\n'));
        if linea == 1 {
            if !delim {
                return Ok(None);
            }
        } else if !cerrado {
            if delim {
                cerrado = true;
                if !elegible(&txt) {
                    return Ok(None);
                }
            }
        } else {
            cuerpo += 1;
            if cuerpo >= LINEAS_CUERPO {
                break;
            }
        }
    }
    Ok(Some(txt).filter(|t| elegible(t)))
}

/// `Ok(None)` si no hay mapa (sin notas elegibles o cap que no admite ni una).
pub fn genera_mapa(kb: &Path, cap: usize) -> Result<Option<Mapa>> {
    Ok(genera_mapa_o_motivo(kb, cap)?.ok())
}

/// Como `genera_mapa`, pero la ausencia de mapa dice por qué.
pub fn genera_mapa_o_motivo(kb: &Path, cap: usize) -> Result<std::result::Result<Mapa, Omitido>> {
    let mut entradas = vec![];
    let mut saltadas = 0;
    for rel in walk_notas(kb, &["archive"])? {
        let nombre = rel.rsplit('/').next().unwrap_or(&rel);
        if nombre.starts_with("_template") {
            continue;
        }
        // Una nota ilegible no tumba el mapa: se salta y se cuenta.
        let contenido = match lee_cabecera(&kb.join(&rel)) {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(_) => {
                saltadas += 1;
                continue;
            }
        };
        let titulo = frontmatter::valor(&contenido, "title")
            .map(|t| frontmatter::sin_comillas(&t))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| stem(nombre));
        let gancho = frontmatter::valor(&contenido, "description")
            .map(|d| frontmatter::sin_comillas(&d))
            .filter(|d| !d.is_empty() && !matches!(d.as_str(), ">" | "|" | ">-" | "|-"))
            .or_else(|| primera_frase(&contenido))
            .unwrap_or_default();
        let carpeta = match rel.split_once('/') {
            Some((c, _)) => format!("{c}/"),
            None => "./".to_string(),
        };
        entradas.push(Entrada {
            carpeta,
            titulo,
            gancho,
            ruta: rel,
        });
    }
    if entradas.is_empty() {
        return Ok(Err(Omitido::SinNotas));
    }
    // El walker ya ordena por ruta; el orden por carpeta + ruta es el
    // alfabético estable que el prompt-cache necesita.
    entradas.sort_by(|a, b| (&a.carpeta, &a.ruta).cmp(&(&b.carpeta, &b.ruta)));
    let total = entradas.len();
    let todas: Vec<&Entrada> = entradas.iter().collect();
    let mapa = |bloque: String, truncado: bool| {
        Ok(Ok(Mapa {
            bloque,
            notas: total,
            truncado,
            saltadas,
        }))
    };

    let raiz = crate::walker::ruta_portable(&kb.to_string_lossy());
    let completo = render(&raiz, &todas, GANCHO_MAX, total);
    if completo.len() <= cap {
        return mapa(completo, false);
    }
    // El gancho más largo que quepa: no se tira presupuesto en recortes más bruscos de lo necesario.
    if render(&raiz, &todas, 0, total).len() <= cap {
        let g = mayor_que_cabe(GANCHO_MAX - 1, |g| {
            render(&raiz, &todas, g, total).len() <= cap
        });
        return mapa(render(&raiz, &todas, g, total), true);
    }
    // Sin ganchos y aun así no cabe: se omiten notas de menor prioridad (core > projects >
    // learnings > resto), conservando el orden de presentación de las que quedan.
    let mut prio: Vec<usize> = (0..total).collect();
    prio.sort_by_key(|&i| (entradas[i].prioridad(), i));
    let seleccion = |n: usize| -> Vec<&Entrada> {
        let mut idx = prio[..n].to_vec();
        idx.sort_unstable();
        idx.into_iter().map(|i| &entradas[i]).collect()
    };
    if render(&raiz, &seleccion(0), 0, total).len() > cap {
        // Ni el encabezado con la línea de omitidas caben: no se sirve mapa.
        return Ok(Err(Omitido::CapDiminuto));
    }
    let n = mayor_que_cabe(total - 1, |n| {
        render(&raiz, &seleccion(n), 0, total).len() <= cap
    });
    mapa(render(&raiz, &seleccion(n), 0, total), true)
}

/// Mayor `x` en `0..=max` con `cabe(x)`, suponiendo `cabe(0)` y que cabe hasta un punto y no más.
fn mayor_que_cabe(max: usize, cabe: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, max);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if cabe(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

fn render(raiz: &str, entradas: &[&Entrada], gancho_max: usize, total: usize) -> String {
    let mut por_carpeta: BTreeMap<&str, Vec<&Entrada>> = BTreeMap::new();
    for &e in entradas {
        por_carpeta.entry(&e.carpeta).or_default().push(e);
    }
    let mut out = String::from(ENCABEZADO);
    out.push('\n');
    out.push_str(AVISO_INDICE);
    out.push('\n');
    // Una sola vez y dentro del cap: sin ella las rutas (relativas) no se pueden abrir con
    // Read desde el repo de un proyecto, que es donde corre casi toda sesión.
    out.push_str(&format!(
        "Raíz: `{raiz}`; las rutas de abajo son relativas a ella.\n"
    ));
    if entradas.iter().any(|e| e.ruta_implicita()) {
        out.push_str(NOTA_RUTA);
        out.push('\n');
    }
    for (carpeta, es) in por_carpeta {
        out.push_str(&format!("\n### {carpeta}\n"));
        for e in es {
            let g = recorta(&e.gancho, gancho_max);
            let ruta = if e.ruta_implicita() {
                String::new()
            } else {
                format!(" · {}", e.ruta)
            };
            if g.is_empty() {
                out.push_str(&format!("- {}{ruta}\n", e.titulo));
            } else {
                out.push_str(&format!("- {} — {g}{ruta}\n", e.titulo));
            }
        }
    }
    let omitidas = total - entradas.len();
    if omitidas > 0 {
        out.push_str(&format!("\n… y {omitidas} notas más: exo targets <tema>\n"));
    }
    out
}

/// Recorta a `max` caracteres; si corta, el último es `…` (dentro del máximo).
fn recorta(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max - 1).collect();
    t.truncate(t.trim_end().len());
    t.push('…');
    t
}

fn stem(nombre: &str) -> String {
    nombre.strip_suffix(".md").unwrap_or(nombre).to_string()
}

/// Primera frase de la primera línea de cuerpo que no es cabecera ni vacía.
fn primera_frase(contenido: &str) -> Option<String> {
    let l = frontmatter::cuerpo(contenido)
        .lines()
        .map(str::trim)
        .find(|l| {
            !l.is_empty() && !l.starts_with('#') && !l.starts_with("---") && !l.starts_with("```")
        })?;
    let l = l.trim_start_matches(['-', '*', '>', ' ']);
    let frase = match l.find(". ") {
        Some(i) => &l[..=i],
        None => l,
    };
    Some(frase.trim().to_string()).filter(|f| !f.is_empty())
}
