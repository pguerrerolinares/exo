//! `exo rules`: reglas duras de proyecto desde la nota de la KB que casa con
//! el repo git del cwd. Solo lectura. Un skip no es un fallo: el consumidor
//! decide si lo muestra; solo un fallo del propio engine sale con exit ≠ 0.

use crate::gitdisco::{self, Lectura};
use crate::hook::guards::recall_avisos::corre_con_deadline;
use anyhow::{Context, Result};
use regex::Regex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const ENCABEZADO: &str = "## Reglas duras";
pub const CAP: usize = 10;

#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Razon {
    SinGit,
    SinNota,
    Ambigua,
    SinSeccion,
    SeccionVacia,
}

impl Razon {
    pub fn como_str(self) -> &'static str {
        match self {
            Razon::SinGit => "sin_git",
            Razon::SinNota => "sin_nota",
            Razon::Ambigua => "ambigua",
            Razon::SinSeccion => "sin_seccion",
            Razon::SeccionVacia => "seccion_vacia",
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Resultado {
    Ok {
        repo: String,
        note: String,
        rules: Vec<String>,
        ignored_lines: Vec<String>,
    },
    Skip {
        repo: Option<String>,
        reason: Razon,
        candidates: Vec<String>,
    },
}

fn skip(repo: Option<String>, reason: Razon, candidates: Vec<String>) -> Resultado {
    Resultado::Skip {
        repo,
        reason,
        candidates,
    }
}

/// ¿Hay una entrada `.git` (fichero o directorio) en `cwd` o sus ancestros?
/// Respeta `GIT_CEILING_DIRECTORIES` como git: el techo y lo de encima no se miran.
fn hay_entrada_git(cwd: &Path) -> bool {
    let techos: Vec<PathBuf> = std::env::var_os("GIT_CEILING_DIRECTORIES")
        .map(|v| {
            std::env::split_paths(&v)
                .filter_map(|p| std::fs::canonicalize(p).ok())
                .collect()
        })
        .unwrap_or_default();
    let inicio = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    inicio
        .ancestors()
        .take_while(|a| !techos.iter().any(|t| t == a))
        .any(|a| a.join(".git").symlink_metadata().is_ok())
}

/// Nombre del repo principal (también desde un worktree). Si git sale con ≠ 0
/// hay dos casos: sin ningún `.git` en los ancestros del cwd es `Ok(None)`
/// (cwd fuera de un repo); con `.git` es un repo roto y `Err` (error del
/// engine, visible). `Err` también si git no se puede lanzar.
/// No se parsea stderr: con `--path-format=absolute` basta el código de salida.
fn clave_repo(cwd: &Path, hasta: Option<Instant>) -> Result<Option<String>> {
    let nombre = |comun: &Path| {
        comun
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    };
    match gitdisco::lee(cwd) {
        Some(Lectura::Fuera) => return Ok(None),
        Some(Lectura::Dentro(a)) => return Ok(nombre(&a.comun)),
        None => {}
    }
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let salida = match hasta {
        None => cmd
            .output()
            .with_context(|| format!("invocar git en {}", cwd.display()))?,
        Some(hasta) => corre_con_deadline(cmd, hasta)
            .with_context(|| format!("invocar git en {}", cwd.display()))?
            .with_context(|| format!("git no respondió a tiempo en {}", cwd.display()))?,
    };
    if !salida.status.success() {
        if hay_entrada_git(cwd) {
            anyhow::bail!("git falla en {} pese a haber un .git", cwd.display());
        }
        return Ok(None);
    }
    let comun = String::from_utf8_lossy(&salida.stdout).trim().to_string();
    let comun = std::fs::canonicalize(&comun).with_context(|| format!("canonicalizar {comun}"))?;
    Ok(nombre(&comun))
}

fn sin_comillas(s: &str) -> &str {
    let s = s.trim();
    for q in ['"', '\''] {
        if let Some(i) = s.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return i;
        }
    }
    s
}

/// Cómo casa una nota con la clave del repo: `Slug` > `Repos` > `Stem`. El slug
/// y `repos:` se declaran a propósito (`repos:` cubre las notas de varios
/// repos, que solo pueden llevar un slug); el stem también lo lleva la nota
/// hermana que nace al partir el canon (`foo — reglas android.md`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Casa {
    Stem,
    Repos,
    Slug,
}

fn casa(clave: &str, contenido: &str, fichero: &Path) -> Option<Casa> {
    let clave = clave.to_lowercase();
    if let Some(slug) = crate::frontmatter::valor(contenido, "slug")
        && sin_comillas(&slug).to_lowercase() == clave
    {
        return Some(Casa::Slug);
    }
    let en_repos = crate::frontmatter::lista(contenido, "repos")
        .iter()
        .any(|r| {
            // Las URLs de clonado traen `.git` o `/` final.
            let r = r.trim_end_matches('/');
            let r = r.strip_suffix(".git").unwrap_or(r);
            r.rsplit('/').next().unwrap_or(r).to_lowercase() == clave
        });
    if en_repos {
        return Some(Casa::Repos);
    }
    let stem = fichero
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = stem.split(" — ").next().unwrap_or(&stem);
    (base.to_lowercase() == clave).then_some(Casa::Stem)
}

/// Ruta relativa a la KB con `/` también en Windows: se une por componentes,
/// nunca con el separador del sistema.
fn une_con_barra(componentes: &[&str]) -> String {
    componentes.join("/")
}

/// Notas `projects/*.md` y `projects/*/*.md` (un solo nivel de subdirectorio),
/// con la ruta relativa a la KB y con `/`. Sin `projects/` legible es `Err`.
fn notas_de_proyecto(kb: &Path) -> Result<Vec<(String, PathBuf)>> {
    let dir = kb.join("projects");
    let lectura = std::fs::read_dir(&dir).with_context(|| format!("leer {}", dir.display()))?;
    let mut notas = Vec::new();
    let mut anade = |ruta: PathBuf, rel: String| {
        if ruta.is_file() && ruta.extension().is_some_and(|e| e == "md") {
            notas.push((rel, ruta));
        }
    };
    for entrada in lectura {
        let entrada = entrada.with_context(|| format!("leer {}", dir.display()))?;
        let ruta = entrada.path();
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        if ruta.is_dir() {
            let sub =
                std::fs::read_dir(&ruta).with_context(|| format!("leer {}", ruta.display()))?;
            for e in sub {
                let e = e.with_context(|| format!("leer {}", ruta.display()))?;
                let n = e.file_name().to_string_lossy().into_owned();
                anade(e.path(), une_con_barra(&["projects", &nombre, &n]));
            }
        } else {
            anade(ruta, une_con_barra(&["projects", &nombre]));
        }
    }
    Ok(notas)
}

/// Candidatas ordenadas de `notas_de_proyecto` que casan con `clave`. Solo
/// cuentan las del mejor rango presente: slug > `repos:` > stem.
fn candidatas(kb: &Path, clave: &str) -> Result<Vec<(String, PathBuf)>> {
    // KB mal apuntada ≠ repo sin nota: sin `projects/` legible todo daría
    // `sin_nota` en silencio.
    let mut halladas = Vec::new();
    for (rel, ruta) in notas_de_proyecto(kb)? {
        let bytes = std::fs::read(&ruta).with_context(|| format!("leer {}", ruta.display()))?;
        if let Some(como) = casa(clave, &String::from_utf8_lossy(&bytes), &ruta) {
            halladas.push((como, rel, ruta));
        }
    }
    let mejor = halladas.iter().map(|(c, ..)| *c).max();
    let mut halladas: Vec<_> = halladas
        .into_iter()
        .filter(|(c, ..)| Some(*c) == mejor)
        .map(|(_, n, r)| (n, r))
        .collect();
    halladas.sort();
    Ok(halladas)
}

/// Qué impone una regla, según su sublínea `check:`.
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Puntero,
    Juicio,
    SinCheck,
}

/// Una regla de la sección con lo que declara su sublínea `check:`.
#[derive(Debug, PartialEq, Eq)]
struct Regla {
    texto: String,
    /// Valor de `check:` sin `juicio`; `None` si la regla es `juicio` o no declara nada.
    ruta: Option<String>,
    juicio: bool,
    /// Valor de `cuando:` tal cual; se valida con `lee_disparador`.
    cuando: Option<String>,
}

/// Hecho de una llamada de herramienta que entrega la regla (sublínea `cuando:`).
#[derive(Debug, Clone)]
pub enum Disparador {
    /// `shell <regex>`: sobre el comando.
    Shell(Regex),
    /// `fichero <regex>`: sobre la ruta editada, relativa a la raíz de su repo.
    Fichero(Regex),
    /// `agente`: la llamada lanza un subagente.
    Agente,
}

/// `Err` con el motivo si el valor de `cuando:` no es un disparador: la regla
/// se queda entonces en el bloque de arranque.
pub fn lee_disparador(valor: &str) -> std::result::Result<Disparador, String> {
    let (clase, resto) = match valor.split_once(char::is_whitespace) {
        Some((c, r)) => (c, r.trim()),
        None => (valor, ""),
    };
    let regex = |de: fn(Regex) -> Disparador| {
        if resto.is_empty() {
            return Err(format!("`{clase}` pide una regex"));
        }
        Regex::new(resto)
            .map(de)
            .map_err(|_| format!("la regex «{resto}» no compila"))
    };
    match clase {
        "shell" => regex(Disparador::Shell),
        "fichero" => regex(Disparador::Fichero),
        "agente" if resto.is_empty() => Ok(Disparador::Agente),
        "agente" => Err("`agente` no lleva nada detrás".into()),
        "" => Err("está vacío (shell, fichero o agente)".into()),
        _ => Err(format!(
            "clase «{clase}» desconocida (shell, fichero o agente)"
        )),
    }
}

/// De dónde sale una regla con disparador.
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Ambito {
    Global,
    Project,
}

/// Regla con `cuando:` válido: no va en el bloque de arranque ni cuenta para
/// el `CAP`; la entrega el guard `regla-cuando` cuando la llamada casa.
#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
pub struct ConDisparador {
    pub rule: String,
    pub when: String,
    pub scope: Ambito,
}

/// Regla cuyo `cuando:` no es un disparador: se queda en el bloque.
#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
pub struct DisparadorInvalido {
    pub rule: String,
    pub when: String,
    pub error: String,
}

/// Reglas de una sección repartidas: las del bloque (sin recortar), las que
/// tienen disparador válido y los `cuando:` inválidos (su regla va al bloque).
#[derive(Default)]
struct Reparto {
    bloque: Vec<Regla>,
    con: Vec<ConDisparador>,
    invalidos: Vec<DisparadorInvalido>,
}

fn reparte(reglas: Vec<Regla>, scope: Ambito) -> Reparto {
    let mut r = Reparto::default();
    for regla in reglas {
        match regla.cuando.as_deref().map(lee_disparador) {
            Some(Ok(_)) => r.con.push(ConDisparador {
                rule: regla.texto,
                when: regla.cuando.unwrap_or_default(),
                scope,
            }),
            Some(Err(error)) => {
                r.invalidos.push(DisparadorInvalido {
                    rule: regla.texto.clone(),
                    when: regla.cuando.clone().unwrap_or_default(),
                    error,
                });
                r.bloque.push(regla);
            }
            None => r.bloque.push(regla),
        }
    }
    r
}

impl Regla {
    fn con_disparador(&self) -> bool {
        self.cuando
            .as_deref()
            .is_some_and(|c| lee_disparador(c).is_ok())
    }

    fn estado(&self) -> Check {
        if self.juicio {
            Check::Juicio
        } else if self.ruta.is_some() {
            Check::Puntero
        } else {
            Check::SinCheck
        }
    }

    /// Ruta a comprobar: primer token del valor, cortado en `::`
    /// (`engine/tests/foo.rs::test`, `scripts/x.sh --flag`).
    fn ruta_comprobable(&self) -> Option<&str> {
        let primero = self.ruta.as_deref()?.split_whitespace().next()?;
        Some(primero.split("::").next().unwrap_or(primero))
    }
}

fn es_juicio(valor: &str) -> bool {
    valor.strip_prefix("juicio").is_some_and(|resto| {
        resto.is_empty() || resto.starts_with(char::is_whitespace) || resto.starts_with('—')
    })
}

/// `None` si no hay encabezado; si no, (reglas, líneas ignoradas). Una línea
/// indentada `check:` o `cuando:` justo tras una regla es su sublínea: ni
/// cuenta como regla ni va a las ignoradas (salvo la segunda de la misma
/// clave en la misma regla, o una vacía o huérfana).
fn lee_seccion(contenido: &str) -> Option<(Vec<Regla>, Vec<String>)> {
    let mut lineas = contenido.lines();
    lineas.find(|l| *l == ENCABEZADO)?;
    let (mut reglas, mut ignoradas): (Vec<Regla>, Vec<String>) = (Vec::new(), Vec::new());
    let mut abierta = false;
    let (mut con_check, mut con_cuando) = (false, false);
    for l in lineas {
        if l.starts_with("## ") {
            break;
        }
        if let Some(texto) = l.strip_prefix("- ")
            && !texto.trim().is_empty()
        {
            reglas.push(Regla {
                texto: texto.to_string(),
                ruta: None,
                juicio: false,
                cuando: None,
            });
            (abierta, con_check, con_cuando) = (true, false, false);
            continue;
        }
        let sub = |clave: &str| {
            l.starts_with([' ', '\t'])
                .then(|| l.trim().strip_prefix(clave))
                .flatten()
                .map(str::trim)
        };
        // Un `cuando:` vacío es un disparador que no vale (se avisa); un `check:` vacío, una
        // línea ignorada como hasta ahora.
        let check = sub("check:").filter(|v| !v.is_empty());
        match (check, sub("cuando:"), reglas.last_mut()) {
            (Some(v), _, Some(r)) if abierta && !con_check => {
                con_check = true;
                if es_juicio(v) {
                    r.juicio = true;
                } else {
                    r.ruta = Some(v.to_string());
                }
            }
            (_, Some(v), Some(r)) if abierta && !con_cuando => {
                con_cuando = true;
                r.cuando = Some(v.to_string());
            }
            _ if l.trim().is_empty() => {}
            _ => {
                abierta = false;
                ignoradas.push(l.to_string());
            }
        }
    }
    Some((reglas, ignoradas))
}

/// Lo que `exo rules` entrega: el resultado del proyecto más las reglas
/// globales y cuántas reglas (de ambas listas) se recortaron al `CAP`.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Salida {
    #[serde(flatten)]
    pub resultado: Resultado,
    pub global: Vec<String>,
    pub truncated: usize,
    /// Solo lo rellena `resuelve` (CLI); `resuelve_hasta` (hook) lo deja vacío.
    pub missing_checks: Vec<CheckFaltante>,
    /// Reglas con `cuando:` válido, globales primero: fuera de `rules`/`global`.
    pub triggered: Vec<ConDisparador>,
    /// Reglas con un `cuando:` que no es un disparador: siguen en el bloque.
    pub invalid_triggers: Vec<DisparadorInvalido>,
}

/// Regla entregada cuyo `check:` apunta a una ruta que no existe en el repo.
#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
pub struct CheckFaltante {
    pub rule: String,
    pub check: String,
}

/// Reparto de `core/reglas-duras.md` (bloque sin recortar); fichero o sección
/// ausentes dan un reparto vacío.
fn lee_global(kb: &Path) -> Result<Reparto> {
    let ruta = kb.join("core/reglas-duras.md");
    let bytes = match std::fs::read(&ruta) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Reparto::default()),
        Err(e) => return Err(e).with_context(|| format!("leer {}", ruta.display())),
    };
    Ok(lee_seccion(&String::from_utf8_lossy(&bytes))
        .map(|(reglas, _)| reparte(reglas, Ambito::Global))
        .unwrap_or_default())
}

/// Como `resuelve_hasta` sin plazo, más `missing_checks`: las reglas entregadas
/// con `check:` a una ruta que no existe bajo la raíz del repo (`--show-toplevel`,
/// no `--git-common-dir`). Solo la CLI paga ese segundo `git`, y solo si alguna
/// regla entregada es `puntero`.
pub fn resuelve(kb: &Path, cwd: &Path) -> Result<Salida> {
    let (mut salida, punteros) = resuelve_con_punteros(kb, cwd, None)?;
    if !punteros.is_empty() {
        let raiz = raiz_repo(cwd)?;
        salida.missing_checks = punteros
            .into_iter()
            .filter(|(_, ruta)| !raiz.join(ruta).exists())
            .map(|(rule, check)| CheckFaltante { rule, check })
            .collect();
    }
    Ok(salida)
}

/// Como `resuelve`, pero `git` muere al llegar a `hasta` (⇒ `Err`) y no
/// comprueba rutas de `check:` (`missing_checks` sale vacío).
pub fn resuelve_hasta(kb: &Path, cwd: &Path, hasta: Option<Instant>) -> Result<Salida> {
    resuelve_con_punteros(kb, cwd, hasta).map(|(s, _)| s)
}

fn raiz_repo(cwd: &Path) -> Result<PathBuf> {
    let salida = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .with_context(|| format!("invocar git en {}", cwd.display()))?;
    anyhow::ensure!(
        salida.status.success(),
        "git rev-parse --show-toplevel falla en {}",
        cwd.display()
    );
    Ok(PathBuf::from(
        String::from_utf8_lossy(&salida.stdout).trim_end_matches(['\n', '\r']),
    ))
}

/// (texto de la regla, ruta a comprobar) de cada regla entregada con estado `puntero`.
type Punteros = Vec<(String, String)>;

fn resuelve_con_punteros(
    kb: &Path,
    cwd: &Path,
    hasta: Option<Instant>,
) -> Result<(Salida, Punteros)> {
    let mut global = lee_global(kb)?;
    let cortadas_global = global.bloque.len().saturating_sub(CAP);
    global.bloque.truncate(CAP);
    let (resultado, cortadas, punteros, proyecto) = resuelve_proyecto(kb, cwd, hasta)?;
    let mut triggered = global.con;
    triggered.extend(proyecto.con);
    let mut invalid_triggers = global.invalidos;
    invalid_triggers.extend(proyecto.invalidos);
    Ok((
        Salida {
            resultado,
            global: global.bloque.into_iter().map(|r| r.texto).collect(),
            truncated: cortadas + cortadas_global,
            missing_checks: vec![],
            triggered,
            invalid_triggers,
        },
        punteros,
    ))
}

/// El `Reparto` devuelto trae solo `con` e `invalidos`: su bloque ya va,
/// recortado, en el `Resultado`.
fn resuelve_proyecto(
    kb: &Path,
    cwd: &Path,
    hasta: Option<Instant>,
) -> Result<(Resultado, usize, Punteros, Reparto)> {
    let sin = |r: Resultado| Ok((r, 0, vec![], Reparto::default()));
    let Some(repo) = clave_repo(cwd, hasta)? else {
        return sin(skip(None, Razon::SinGit, vec![]));
    };
    let cands = candidatas(kb, &repo)?;
    let (note, ruta) = match cands.as_slice() {
        [] => return sin(skip(Some(repo), Razon::SinNota, vec![])),
        [uno] => uno.clone(),
        varias => {
            let nombres = varias.iter().map(|(n, _)| n.clone()).collect();
            return sin(skip(Some(repo), Razon::Ambigua, nombres));
        }
    };
    let bytes = std::fs::read(&ruta).with_context(|| format!("leer {}", ruta.display()))?;
    let Some((reglas, ignored_lines)) = lee_seccion(&String::from_utf8_lossy(&bytes)) else {
        return sin(skip(Some(repo), Razon::SinSeccion, vec![]));
    };
    if reglas.is_empty() {
        return sin(skip(Some(repo), Razon::SeccionVacia, vec![]));
    }
    // Las reglas con disparador también se entregan: su `check:` roto se avisa igual.
    let (con, bloque): (Vec<_>, Vec<_>) = reglas.iter().partition(|r| r.con_disparador());
    let punteros = bloque
        .into_iter()
        .take(CAP)
        .chain(con)
        .filter(|r| r.estado() == Check::Puntero)
        .filter_map(|r| Some((r.texto.clone(), r.ruta_comprobable()?.to_string())))
        .collect();
    let mut reparto = reparte(reglas, Ambito::Project);
    let mut reglas = std::mem::take(&mut reparto.bloque);
    let cortadas = reglas.len().saturating_sub(CAP);
    reglas.truncate(CAP);
    let rules = reglas.into_iter().map(|r| r.texto).collect();
    Ok((
        Resultado::Ok {
            repo,
            note,
            rules,
            ignored_lines,
        },
        cortadas,
        punteros,
        reparto,
    ))
}

/// Nota cuyo bloque de arranque (las reglas sin `cuando:` válido) supera el `CAP`.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Exceso {
    pub nota: String,
    /// Reglas del bloque, sin las que tienen disparador.
    pub reglas: usize,
}

/// Estado de la sección `## Reglas duras` de una nota frente al `CAP`.
/// `AlCap`: lo siguiente que entre desplaza a otra regla.
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Ok,
    AlCap,
    Excede,
    SinSeccion,
    SeccionVacia,
    /// Nota con `anexo: true`: no es la ficha de un repo, así que no se le
    /// exige sección. Prima sobre los demás estados.
    Anexo,
}

impl Estado {
    pub fn como_str(self) -> &'static str {
        match self {
            Estado::Ok => "ok",
            Estado::AlCap => "al_cap",
            Estado::Excede => "excede",
            Estado::SinSeccion => "sin_seccion",
            Estado::SeccionVacia => "seccion_vacia",
            Estado::Anexo => "anexo",
        }
    }
}

fn es_verdadero(texto: &str, clave: &str) -> bool {
    crate::frontmatter::valor(texto, clave).is_some_and(|v| sin_comillas(&v) == "true")
}

/// Cobertura de una nota: cuántas reglas duras declara y su estado.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Cobertura {
    pub nota: String,
    pub reglas: usize,
    pub estado: Estado,
    /// Recuento por `check:` sobre todas las reglas de la sección, también las
    /// que pasan del `CAP`.
    pub puntero: usize,
    pub juicio: usize,
    pub sin_check: usize,
    /// Reglas con `cuando:` válido: van incluidas en `reglas`, pero no en el
    /// bloque de arranque, así que no cuentan para el estado frente al `CAP`.
    /// Solo sale en el JSON si hay alguna.
    #[serde(skip_serializing_if = "es_cero")]
    pub con_disparador: usize,
}

/// Suma de `cobertura` sobre todas las notas.
#[derive(Debug, Serialize, PartialEq, Eq, Default)]
pub struct Totales {
    pub reglas: usize,
    pub puntero: usize,
    pub juicio: usize,
    pub sin_check: usize,
    #[serde(skip_serializing_if = "es_cero")]
    pub con_disparador: usize,
}

fn es_cero(n: &usize) -> bool {
    *n == 0
}

pub fn totales(filas: &[Cobertura]) -> Totales {
    filas.iter().fold(Totales::default(), |mut t, c| {
        t.reglas += c.reglas;
        t.puntero += c.puntero;
        t.juicio += c.juicio;
        t.sin_check += c.sin_check;
        t.con_disparador += c.con_disparador;
        t
    })
}

/// Notas de `projects/*.md`, `projects/*/*.md` y `core/reglas-duras.md` con
/// su número de reglas duras y su estado, ordenadas por ruta. Informativo:
/// incluye las notas sin sección. Una KB sin `projects/` ni global da vacío.
/// No toca git.
pub fn cobertura(kb: &Path) -> Result<Vec<Cobertura>> {
    let mut notas = if kb.join("projects").is_dir() {
        notas_de_proyecto(kb)?
    } else {
        vec![]
    };
    let global = kb.join("core/reglas-duras.md");
    if global.is_file() {
        notas.push((une_con_barra(&["core", "reglas-duras.md"]), global));
    }
    let mut filas = Vec::new();
    for (nota, ruta) in notas {
        let bytes = std::fs::read(&ruta).with_context(|| format!("leer {}", ruta.display()))?;
        let texto = String::from_utf8_lossy(&bytes);
        let seccion = lee_seccion(&texto).map(|(r, _)| r);
        let cuenta = |e: Check| seccion.iter().flatten().filter(|r| r.estado() == e).count();
        let (puntero, juicio, sin_check) = (
            cuenta(Check::Puntero),
            cuenta(Check::Juicio),
            cuenta(Check::SinCheck),
        );
        let reglas = seccion.as_ref().map(Vec::len);
        let con_disparador = seccion
            .iter()
            .flatten()
            .filter(|r| r.con_disparador())
            .count();
        let estado = match reglas {
            _ if es_verdadero(&texto, "anexo") => Estado::Anexo,
            None => Estado::SinSeccion,
            Some(0) => Estado::SeccionVacia,
            Some(n) if n - con_disparador > CAP => Estado::Excede,
            Some(n) if n - con_disparador == CAP => Estado::AlCap,
            Some(_) => Estado::Ok,
        };
        filas.push(Cobertura {
            nota,
            reglas: reglas.unwrap_or(0),
            estado,
            puntero,
            juicio,
            sin_check,
            con_disparador,
        });
    }
    filas.sort_by(|a, b| a.nota.cmp(&b.nota));
    Ok(filas)
}

/// Fichas de `projects/` que no inyectarían reglas porque no casan con ningún
/// repo (ni `slug` ni `repos:`) o no tienen `## Reglas duras`. Se saltan las
/// notas de la semilla (`semilla: true`, entre ellas `_template.md`) y los
/// anexos sin repo (`anexo: true`). Ordenadas por ruta. Una KB sin `projects/` da vacío. No toca git.
pub fn fichas_sin_reglas(kb: &Path) -> Result<Vec<String>> {
    if !kb.join("projects").is_dir() {
        return Ok(vec![]);
    }
    let mut sin = Vec::new();
    for (nota, ruta) in notas_de_proyecto(kb)? {
        let bytes = std::fs::read(&ruta).with_context(|| format!("leer {}", ruta.display()))?;
        let texto = String::from_utf8_lossy(&bytes);
        if es_verdadero(&texto, "semilla") || es_verdadero(&texto, "anexo") {
            continue;
        }
        let con_clave = crate::frontmatter::valor(&texto, "slug")
            .is_some_and(|v| !sin_comillas(&v).is_empty())
            || !crate::frontmatter::lista(&texto, "repos").is_empty();
        if !con_clave || lee_seccion(&texto).is_none() {
            sin.push(nota);
        }
    }
    sin.sort();
    Ok(sin)
}

/// Notas de `cobertura` con más de `CAP` reglas. Sin sección o vacía no es
/// exceso; una KB sin `projects/` ni global tampoco. No toca git.
pub fn check(kb: &Path) -> Result<Vec<Exceso>> {
    Ok(cobertura(kb)?
        .into_iter()
        .filter(|c| c.estado == Estado::Excede)
        .map(|c| Exceso {
            nota: c.nota,
            reglas: c.reglas - c.con_disparador,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb_con(fichas: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("projects")).unwrap();
        for (nombre, cuerpo) in fichas {
            std::fs::write(dir.path().join("projects").join(nombre), cuerpo).unwrap();
        }
        dir
    }

    #[test]
    fn fichas_sin_reglas_pide_clave_y_seccion_y_salta_la_semilla() {
        let kb = kb_con(&[
            (
                "_template.md",
                "---
semilla: true
---
x
",
            ),
            (
                "completa.md",
                "---
repos: [a]
---
## Reglas duras
",
            ),
            (
                "con-slug.md",
                "---
slug: b
---
## Reglas duras
",
            ),
            (
                "sin-clave.md",
                "---
tags: [x]
---
## Reglas duras
",
            ),
            (
                "sin-seccion.md",
                "---
slug: c
---
hola
",
            ),
            (
                "repos-vacio.md",
                "---
repos: []
---
## Reglas duras
",
            ),
        ]);
        assert_eq!(
            fichas_sin_reglas(kb.path()).unwrap(),
            [
                "projects/repos-vacio.md",
                "projects/sin-clave.md",
                "projects/sin-seccion.md"
            ]
        );
    }

    #[test]
    fn fichas_sin_reglas_de_una_kb_sin_projects_es_vacio() {
        let dir = tempfile::tempdir().unwrap();
        assert!(fichas_sin_reglas(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn une_con_barra_nunca_usa_el_separador_del_sistema() {
        assert_eq!(une_con_barra(&["projects", "x", "y.md"]), "projects/x/y.md");
    }
}
