//! Lee del disco lo que SessionStart preguntaba a `git` (toplevel, git-common-dir,
//! `remote.origin.url` y una ref): en un Windows cargado, crear cada proceso cuesta más que
//! el propio git. `None` significa «no lo sé con certeza» y el llamador pregunta a git.
//! La paridad con git la fija `tests/gitdisco.rs`.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Lectura {
    /// Ningún `.git` en los ancestros.
    Fuera,
    Dentro(Arbol),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Arbol {
    /// Lo que da `rev-parse --show-toplevel`.
    pub raiz: PathBuf,
    /// `--git-common-dir`, absoluto y canónico.
    pub comun: PathBuf,
    /// `remote.origin.url` de la config del repo (y del árbol, con `extensions.worktreeConfig`);
    /// la global y la de sistema no se miran.
    pub url: Option<String>,
}

/// Variables que cambian qué repo o qué config ve git.
const MANDAN: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_CEILING_DIRECTORIES",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
];

fn entorno_manda() -> bool {
    std::env::vars_os().any(|(k, _)| {
        let k = k.to_string_lossy().to_ascii_uppercase();
        k.starts_with("GIT_CONFIG") || MANDAN.contains(&k.as_str())
    })
}

pub fn lee(cwd: &Path) -> Option<Lectura> {
    if entorno_manda() {
        return None;
    }
    lee_disco(cwd)
}

/// `lee` sin mirar el entorno: para que los tests no dependan del que heredan.
#[doc(hidden)]
pub fn lee_disco(cwd: &Path) -> Option<Lectura> {
    let inicio = canonico(cwd)?;
    if !inicio.is_dir() {
        return None;
    }
    for dir in inicio.ancestors() {
        let punto = dir.join(".git");
        match std::fs::metadata(&punto) {
            Ok(m) => return arbol(dir, &punto, m.is_dir()).map(Lectura::Dentro),
            // Un symlink roto existe aunque su destino no.
            Err(e) if e.kind() == ErrorKind::NotFound && punto.symlink_metadata().is_err() => {}
            Err(_) => return None,
        }
        // Dentro de un `.git` o de un repo bare.
        let es_gitdir = dir.join("HEAD").is_file()
            && (dir.join("objects").is_dir() || dir.join("commondir").is_file());
        if es_gitdir || cambia_de_disco(dir) {
            return None;
        }
    }
    Some(Lectura::Fuera)
}

/// git no sube más allá del punto de montaje.
#[cfg(unix)]
fn cambia_de_disco(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    dir.parent().is_some_and(|p| dev(p) != dev(dir))
}

#[cfg(not(unix))]
fn cambia_de_disco(_: &Path) -> bool {
    false
}

/// git rechaza un repo de otro usuario (`safe.directory`), también git for Windows. Este
/// lector solo lo comprueba en unix: en Windows lee un repo que git rechazaría. Compararlo
/// allí exige los SID del fichero y del token (y la excepción de Administradores) por FFI.
#[cfg(unix)]
fn ajeno(p: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: `geteuid` no tiene precondiciones ni puede fallar.
    let yo = unsafe { libc::geteuid() };
    std::fs::metadata(p).map_or(true, |m| m.uid() != yo)
}

#[cfg(not(unix))]
fn ajeno(_: &Path) -> bool {
    false
}

/// Canónica y, en Windows, escrita como la escribe git: sin `\\?\` y con `/`.
fn canonico(p: &Path) -> Option<PathBuf> {
    let c = std::fs::canonicalize(p).ok()?;
    #[cfg(windows)]
    {
        let s = c.to_str()?.strip_prefix(r"\\?\")?;
        if s.starts_with("UNC\\") {
            return None;
        }
        Some(PathBuf::from(s.replace('\\', "/")))
    }
    #[cfg(not(windows))]
    Some(c)
}

fn es_oid(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn arbol(raiz: &Path, punto: &Path, es_dir: bool) -> Option<Arbol> {
    let sin_salto = |s: &str| s.trim_end_matches(['\n', '\r']).to_string();
    let gitdir = if es_dir {
        punto.to_path_buf()
    } else {
        let texto = std::fs::read_to_string(punto).ok()?;
        raiz.join(sin_salto(texto.strip_prefix("gitdir: ")?))
    };
    let gitdir = canonico(&gitdir)?;
    let comun = match std::fs::read_to_string(gitdir.join("commondir")) {
        Ok(t) => canonico(&gitdir.join(sin_salto(&t)))?,
        Err(e) if e.kind() == ErrorKind::NotFound => gitdir.clone(),
        Err(_) => return None,
    };
    let head = std::fs::read_to_string(gitdir.join("HEAD")).ok()?;
    let head = head.trim_end();
    let head_vale = match head.strip_prefix("ref:") {
        Some(r) => r.trim_start().starts_with("refs/"),
        None => es_oid(head),
    };
    if !head_vale || !comun.join("objects").is_dir() || !comun.join("refs").is_dir() {
        return None;
    }
    if ajeno(raiz) || ajeno(&gitdir) {
        return None;
    }
    let config = std::fs::read_to_string(comun.join("config")).ok()?;
    let mut config = lee_config(&config, false)?;
    if config.worktree_config {
        // La del árbol, en SU gitdir; se lee después, así que su url manda.
        match std::fs::read_to_string(gitdir.join("config.worktree")) {
            Ok(t) => config.url = lee_config(&t, true)?.url.or(config.url),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return None,
        }
    }
    Some(Arbol {
        raiz: raiz.to_path_buf(),
        url: config.url,
        comun,
    })
}

struct Config {
    /// La última `remote.origin.url`, como `config --get`.
    url: Option<String>,
    worktree_config: bool,
}

fn booleano(v: Option<&str>) -> Option<bool> {
    match v.map(str::to_ascii_lowercase).as_deref() {
        None | Some("true" | "yes" | "on" | "1") => Some(true),
        Some("false" | "no" | "off" | "0" | "") => Some(false),
        _ => None,
    }
}

/// `None` ante cualquier cosa que obligue a git a mirar en otro sitio o que este lector no
/// entienda. `del_arbol`: es `config.worktree`, donde no caben `extensions`.
fn lee_config(texto: &str, del_arbol: bool) -> Option<Config> {
    let mut seccion = String::new();
    let mut sub = None;
    let mut url = None;
    let mut worktree_config = false;
    // Extensiones que git solo admite con `repositoryformatversion = 1`.
    let (mut version_1, mut solo_v1) = (false, false);
    for linea in texto.trim_start_matches('\u{feff}').lines() {
        let l = linea.trim_start();
        if l.is_empty() || l.starts_with(['#', ';']) {
            continue;
        }
        let nombre_vale =
            |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if let Some(r) = l.strip_prefix('[') {
            let (cabecera, resto) = r.split_once(']')?;
            let resto = resto.trim_start();
            if !(resto.is_empty() || resto.starts_with(['#', ';'])) {
                return None;
            }
            let (n, s) = match cabecera.split_once(' ') {
                Some((n, s)) => {
                    let s = s.strip_prefix('"')?.strip_suffix('"')?;
                    if s.contains(['"', '\\']) {
                        return None;
                    }
                    (n, Some(s.to_string()))
                }
                None => (cabecera, None),
            };
            seccion = n.to_ascii_lowercase();
            sub = s;
            if !nombre_vale(&seccion)
                || matches!(seccion.as_str(), "include" | "includeif")
                || (seccion == "extensions" && (del_arbol || sub.is_some()))
            {
                return None;
            }
            continue;
        }
        let (clave, valor) = match l.split_once('=') {
            Some((c, v)) => (c.trim_end(), Some(valor_de(v)?)),
            // Sin `=` git no admite ni un comentario detrás.
            None => (l.trim_end(), None),
        };
        // git exige letra inicial en la clave: `1url` es fatal.
        if seccion.is_empty()
            || !nombre_vale(clave)
            || !clave.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            return None;
        }
        match (
            seccion.as_str(),
            sub.as_deref(),
            clave.to_ascii_lowercase().as_str(),
        ) {
            ("core", None, "worktree") => return None,
            ("core", None, "bare")
                if !valor
                    .as_deref()
                    .is_some_and(|v| v.eq_ignore_ascii_case("false")) =>
            {
                return None;
            }
            ("core", None, "repositoryformatversion") => match valor.as_deref() {
                Some("0") => version_1 = false,
                Some("1") => version_1 = true,
                _ => return None,
            },
            ("extensions", None, "worktreeconfig") => {
                worktree_config = booleano(valor.as_deref())?;
            }
            ("extensions", None, "partialclone" | "noop") => {}
            ("extensions", None, "objectformat") => solo_v1 = true,
            // `refStorage` cambia dónde están las refs; lo demás, no se sabe.
            ("extensions", ..) => return None,
            ("remote", Some("origin"), "url") => url = Some(valor?),
            _ => {}
        }
    }
    (version_1 || !solo_v1).then_some(Config {
        url,
        worktree_config,
    })
}

/// Valor de una línea de config: comillas, escapes y comentarios. Las continuaciones de
/// línea no se soportan.
fn valor_de(v: &str) -> Option<String> {
    let mut salida = String::new();
    let mut blancos = String::new();
    let mut comillas = false;
    let mut chars = v.trim_start().chars();
    while let Some(c) = chars.next() {
        let c = match c {
            '#' | ';' if !comillas => break,
            c if c.is_whitespace() && !comillas => {
                blancos.push(c);
                continue;
            }
            '"' => {
                comillas = !comillas;
                salida.push_str(&std::mem::take(&mut blancos));
                continue;
            }
            '\\' => match chars.next()? {
                c @ ('"' | '\\') => c,
                'n' => '\n',
                't' => '\t',
                'b' => '\u{8}',
                _ => return None,
            },
            c => c,
        };
        salida.push_str(&std::mem::take(&mut blancos));
        salida.push(c);
    }
    (!comillas).then_some(salida)
}

/// ¿Existe la ref `nombre` (`refs/…`)? Suelta o empaquetada; `None` si es simbólica o ilegible.
pub fn hay_ref(comun: &Path, nombre: &str) -> Option<bool> {
    match std::fs::read_to_string(comun.join(nombre)) {
        Ok(t) => es_oid(t.trim_end()).then_some(true),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            match std::fs::read_to_string(comun.join("packed-refs")) {
                Ok(t) => Some(t.lines().any(|l| {
                    l.split_once(' ')
                        .is_some_and(|(oid, r)| es_oid(oid) && r == nombre)
                })),
                Err(e) if e.kind() == ErrorKind::NotFound => Some(false),
                Err(_) => None,
            }
        }
        Err(_) => None,
    }
}
