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
use std::path::Path;

pub const ENCABEZADO: &str = "## Mapa de la KB";

/// Default de `mapa_cap` (B): precedencia `EXO_MAPA_CAP` > `[uso].mapa_cap` > este.
pub const MAPA_CAP_DEFECTO: usize = 6500;

const NOTA_RUTA: &str =
    "Ruta = `<carpeta>/<título>.md` salvo que se indique otra; ábrela con Read.";

/// Largo máximo del gancho antes de aplicar el cap.
const GANCHO_MAX: usize = 90;

#[derive(Debug, PartialEq, Eq)]
pub struct Mapa {
    pub bloque: String,
    /// Notas del mapa (todas las elegibles, entren o no en el cap).
    pub notas: usize,
    /// Hubo recorte de ganchos por debajo de `GANCHO_MAX` u omisión de notas.
    pub truncado: bool,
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
}

/// `Ok(None)` si la KB no tiene ninguna nota elegible (no se emite bloque vacío).
pub fn genera_mapa(kb: &Path, cap: usize) -> Result<Option<Mapa>> {
    let mut entradas = vec![];
    for rel in walk_notas(kb, &["archive"])? {
        let nombre = rel.rsplit('/').next().unwrap_or(&rel);
        if nombre.starts_with("_template") {
            continue;
        }
        // Una nota ilegible no tumba el mapa: se salta.
        let Ok(contenido) = std::fs::read_to_string(kb.join(&rel)) else {
            continue;
        };
        if !matches!(frontmatter::tier(&contenido).as_str(), "core" | "stable") {
            continue;
        }
        let titulo = frontmatter::valor(&contenido, "title")
            .map(|t| desenvuelve(&t))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| stem(nombre));
        let gancho = frontmatter::valor(&contenido, "description")
            .map(|d| desenvuelve(&d))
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
        return Ok(None);
    }
    // El walker ya ordena por ruta; el orden por carpeta + ruta es el
    // alfabético estable que el prompt-cache necesita.
    entradas.sort_by(|a, b| (&a.carpeta, &a.ruta).cmp(&(&b.carpeta, &b.ruta)));
    let total = entradas.len();

    let completo = render(&entradas, GANCHO_MAX, total);
    if completo.len() <= cap {
        return Ok(Some(Mapa {
            bloque: completo,
            notas: total,
            truncado: false,
        }));
    }
    // El gancho más largo que quepa: no se tira presupuesto en recortes más bruscos de lo necesario.
    for g in (0..GANCHO_MAX).rev() {
        let b = render(&entradas, g, total);
        if b.len() <= cap {
            return Ok(Some(Mapa {
                bloque: b,
                notas: total,
                truncado: true,
            }));
        }
    }
    // Sin ganchos y aun así no cabe: se omiten notas por el final.
    for n in (0..total).rev() {
        let b = render(&entradas[..n], 0, total);
        if b.len() <= cap {
            return Ok(Some(Mapa {
                bloque: b,
                notas: total,
                truncado: true,
            }));
        }
    }
    // Ni el encabezado + línea de omitidas caben: el cap no permite servir mapa.
    Ok(None)
}

fn render(entradas: &[Entrada], gancho_max: usize, total: usize) -> String {
    let mut por_carpeta: BTreeMap<&str, Vec<&Entrada>> = BTreeMap::new();
    for e in entradas {
        por_carpeta.entry(&e.carpeta).or_default().push(e);
    }
    let mut out = String::from(ENCABEZADO);
    out.push('\n');
    if entradas.iter().any(Entrada::ruta_implicita) {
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

/// Quita comillas simples/dobles envolventes del escalar YAML.
fn desenvuelve(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].trim().to_string();
        }
    }
    v.to_string()
}

/// Primera frase de la primera línea de cuerpo que no es cabecera ni vacía.
fn primera_frase(contenido: &str) -> Option<String> {
    let mut lineas = contenido.lines();
    let mut cuerpo: Vec<&str> = vec![];
    if lineas.clone().next().is_some_and(|l| l.trim_end() == "---") {
        lineas.next();
        let mut cerrado = false;
        for l in lineas.by_ref() {
            if l.trim_end() == "---" {
                cerrado = true;
                break;
            }
        }
        if !cerrado {
            return None;
        }
        cuerpo.extend(lineas);
    } else {
        cuerpo.extend(lineas);
    }
    let l = cuerpo.iter().map(|l| l.trim()).find(|l| {
        !l.is_empty() && !l.starts_with('#') && !l.starts_with("---") && !l.starts_with("```")
    })?;
    let l = l.trim_start_matches(['-', '*', '>', ' ']);
    let frase = match l.find(". ") {
        Some(i) => &l[..=i],
        None => l,
    };
    Some(frase.trim().to_string()).filter(|f| !f.is_empty())
}
