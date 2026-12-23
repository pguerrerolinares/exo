//! Parte del guard secretos: comandos que imprimen el entorno entero. Lo que imprime una tool se
//! queda en el transcript de la sesión, y ahí van las claves que cargó `~/.zshrc`.
//!
//! El caso que lo motivó no fue `env`, sino `export $(grep X .env | head -1)`: la sustitución
//! salió vacía y `export` sin argumentos lista todas las variables con su valor. Por eso un
//! `export` (o `set`) cuyos argumentos son solo sustituciones sin comillas cuenta como volcado.
//!
//! Heurística por segmento de shell, no un parser. No ve un volcado desde otro lenguaje
//! (`python -c 'print(os.environ)'`), dentro de un script ya escrito, ni el fichero que guarda
//! las claves.

use super::estado_compartido::{ASIGNACION, ENVOLTORIOS, MARCADOR, SUSTITUCION};
use crate::hook::shell_literal::sin_texto_literal;
use regex::Regex;
use std::sync::LazyLock;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex válida")
}

static REDIRECCION: LazyLock<Regex> = LazyLock::new(|| re(r"(?:\d+|&)?[<>]{1,2}&?\s*[^\s<>]+"));
static A_NULL: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|[^\d])(?:1|&)?>{1,2}\s*/dev/null"));
static PROC_ENVIRON: LazyLock<Regex> = LazyLock::new(|| re(r"/proc/[^/\s]+/environ\b"));
static PS_ENV: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^\s*(?:get-childitem|get-item|gci|gi|dir|ls)\s+(?:-path\s+)?env:[\\/]?\*?\s*$")
});
/// Filtros que solo dejan pasar nombres o un recuento, nunca un valor.
static SOLO_NOMBRES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"^\s*(?:wc\b|grep\s(?:.*\s)?-[a-zA-Z]*[cq]|cut\s(?:.*\s)?-d\s*['"]?=['"]?\s(?:.*\s)?-f\s*1(?:\s|$)|sed\s.*=\.\*/|awk\s.*-F\s*['"]?=.*print\s*\S?1\b)"#,
    )
});

/// `| grep NOMBRE`: es la forma normal de mirar una variable y no lista el entorno.
static GREP: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*[ef]?grep\s(.*)$"));
static INVIERTE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?:^|\s)(?:-[a-zA-Z]*v[a-zA-Z]*|--invert-match)(?:\s|$)"));
static NOMBRE: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|[^-\w])\w*[A-Za-z]\w"));
static CREDENCIAL: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)key|token|secret|passw|credential|clave"));

/// Un grep que elige por nombre y no va a por credenciales. `env | grep ANTHROPIC` pasa: el
/// guard corta el listado entero, no sabe qué variable de un proveedor es la clave.
fn elige_por_nombre(seg: &str) -> bool {
    GREP.captures(seg).is_some_and(|c| {
        !INVIERTE.is_match(&c[1]) && NOMBRE.is_match(&c[1]) && !CREDENCIAL.is_match(&c[1])
    })
}

struct Segmento {
    texto: String,
    /// Le sigue un `|` simple: su salida la lee el segmento siguiente.
    tuberia: bool,
    /// El texto desde aquí hasta el siguiente comando, sin partir por el `(` o el `|` de un
    /// patrón: dentro de `ssh h 'sh -c "env | grep -E \"^(A|B)\""'` las comillas ya no protegen.
    entero: String,
}

fn hasta_el_siguiente(c: &[char]) -> String {
    let s: String = c.iter().collect();
    let fin = [" |", ";", "\n", "&&"]
        .iter()
        .filter_map(|x| s.find(x))
        .min();
    s[..fin.unwrap_or(s.len())].to_string()
}

/// Parte en comandos. No lo son la etiqueta de un `case` (`env) …`: un `)` sin su `(`) ni el
/// argumento de una llamada (`Counter(set)`, Python que recibe un heredoc por ssh).
fn segmentos(s: &str) -> Vec<Segmento> {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut buf, mut abiertos) = (vec![], String::new(), 0usize);
    let (mut llamada, mut desde) = (false, 0);
    let mut i = 0;
    while i < c.len() {
        let sig = c.get(i + 1).copied();
        let redirige = c[i] == '&' && (sig == Some('>') || (i > 0 && "<>".contains(c[i - 1])));
        if redirige || !";|&\n()".contains(c[i]) {
            buf.push(c[i]);
            i += 1;
            continue;
        }
        let doble = matches!(c[i], '|' | '&') && sig == Some(c[i]);
        let etiqueta = c[i] == ')' && abiertos == 0;
        match c[i] {
            '(' => abiertos += 1,
            ')' => abiertos = abiertos.saturating_sub(1),
            _ => {}
        }
        let texto = std::mem::take(&mut buf);
        if !etiqueta && !llamada {
            out.push(Segmento {
                texto,
                tuberia: c[i] == '|' && !doble,
                entero: hasta_el_siguiente(&c[desde..]),
            });
        }
        llamada = c[i] == '(' && i > 0 && (c[i - 1].is_alphanumeric() || c[i - 1] == '_');
        i += if doble { 2 } else { 1 };
        desde = i;
    }
    out.push(Segmento {
        texto: buf,
        tuberia: false,
        entero: hasta_el_siguiente(&c[desde..]),
    });
    out
}

/// Nada, o solo sustituciones sin comillas: si salen vacías, el comando queda sin argumentos.
fn vacio(a: &[&str]) -> bool {
    a.iter().all(|x| *x == MARCADOR)
}

fn es_env(x: &str) -> bool {
    matches!(x.trim_matches(['"', '\'']), "env" | "printenv")
}

/// El comando que vuelca el entorno en este segmento, si lo hay.
fn vuelca(t: &[&str]) -> Option<&'static str> {
    let i = t.iter().position(|x| {
        !ASIGNACION.is_match(x) && (*x == "env" || !ENVOLTORIOS.contains(x)) && *x != "builtin"
    })?;
    let a = &t[i + 1..];
    let cmd = t[i].trim_matches(['"', '\'']);
    match cmd.rsplit('/').next().unwrap_or(cmd) {
        "env" => {
            let mut j = 0;
            while let Some(x) = a.get(j) {
                match *x {
                    "-u" | "--unset" | "-C" | "--chdir" => j += 2,
                    "-0" | "--null" => j += 1,
                    x if ASIGNACION.is_match(x) || x.starts_with("--unset=") => j += 1,
                    // `-i` parte de un entorno vacío; con otra opción no se adivina.
                    x if x.starts_with('-') => return None,
                    _ => break,
                }
            }
            let resto = a.get(j..).unwrap_or(&[]);
            if vacio(resto) {
                Some("env")
            } else {
                vuelca(resto)
            }
        }
        "printenv" => a
            .iter()
            .all(|x| matches!(*x, "-0" | "--null"))
            .then_some("printenv"),
        "export" => {
            let a: Vec<&str> = a.iter().copied().filter(|x| *x != "-p").collect();
            vacio(&a).then_some("export")
        }
        "set" => vacio(a).then_some("set"),
        "declare" | "typeset" => a
            .iter()
            .all(|x| matches!(*x, "-p" | "-x" | "-px" | "-xp"))
            .then_some("declare"),
        "cat" | "tr" | "strings" | "xargs" | "head" | "sed" => a
            .iter()
            .any(|x| PROC_ENVIRON.is_match(x))
            .then_some("/proc/<pid>/environ"),
        // El entorno de un contenedor o de otra máquina lleva las mismas claves.
        "docker" | "podman" | "kubectl" | "docker-compose" => (a.last().is_some_and(|x| es_env(x))
            && a.iter().any(|x| matches!(*x, "exec" | "run")))
        .then_some("env"),
        "ssh" => (a.len() > 1 && a.last().is_some_and(|x| es_env(x))).then_some("env"),
        "sh" | "bash" | "zsh" | "dash" => match a {
            [.., c, x] if c.starts_with('-') && c.ends_with('c') && es_env(x) => Some("env"),
            _ => None,
        },
        _ => None,
    }
}

fn en_segmentos(s: &str) -> Option<&'static str> {
    let segs = segmentos(s);
    segs.iter().enumerate().find_map(|(i, seg)| {
        // `/proc/self/environ` suele llegar por `<`: se mira antes de quitar redirecciones.
        let texto = if PROC_ENVIRON.is_match(&seg.texto) {
            seg.texto.replace('<', " ")
        } else {
            REDIRECCION.replace_all(&seg.texto, " ").into_owned()
        };
        let mut t: Vec<&str> = texto.split_whitespace().collect();
        // El cierre de `bash -c '…; env'` o de `{ env; }` no es un argumento.
        if let Some(u) = t.last_mut() {
            *u = u.trim_end_matches(['\'', '"']);
        }
        t.retain(|x| !x.is_empty() && *x != "}");
        let que = vuelca(&t)?;
        if A_NULL.is_match(&seg.texto) {
            return None;
        }
        let filtrado = segs[i..]
            .windows(2)
            .take_while(|w| w[0].tuberia)
            .any(|w| SOLO_NOMBRES.is_match(&w[1].texto) || elige_por_nombre(&w[1].entero));
        (!filtrado).then_some(que)
    })
}

/// Qué comando de `cmd` imprime el entorno entero, si alguno lo hace.
pub fn volcado(cmd: &str, powershell: bool) -> Option<&'static str> {
    if powershell {
        return cmd
            .split([';', '|', '\n'])
            .any(|s| PS_ENV.is_match(s))
            .then_some("Get-ChildItem Env:");
    }
    let mut plano = sin_texto_literal(cmd).unwrap_or_else(|| cmd.to_string());
    let mut textos = vec![];
    // De dentro afuera, como en estado-compartido. Lo que captura `$(…)` no se imprime ahí
    // mismo, pero `x=$(env)` acaba en un `echo "$x"`: se mira igual.
    loop {
        let mut dentro = vec![];
        let sig = SUSTITUCION
            .replace_all(&plano, |c: &regex::Captures| {
                let m = &c[0];
                let ini = if m.starts_with('$') { 2 } else { 1 };
                dentro.push(m[ini..m.len() - 1].to_string());
                MARCADOR
            })
            .into_owned();
        if dentro.is_empty() {
            break;
        }
        textos.extend(dentro);
        plano = sig;
    }
    textos.push(plano);
    textos.iter().find_map(|t| en_segmentos(t))
}
