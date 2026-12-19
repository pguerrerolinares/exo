//! Detector de secretos puro (sin E/S): dos niveles, A bloquea y B solo se
//! informa. Familias de prefijo adaptadas de gitleaks (MIT) y ripsecrets
//! (MIT); los titulares de copyright no se han podido verificar contra sus
//! `LICENSE`, por eso se cita solo proyecto y licencia.
//!
//! Escapa una marca (`MARCA_PERMITE`) en la propia línea. Ningún `Hallazgo`
//! lleva el valor: la `muestra` es `<4 primeros>…(<largo>)` o el nombre de la
//! regla cuando ni siquiera 4 caracteres deben salir.

use regex::Regex;
use std::sync::LazyLock;

pub const MARCA_PERMITE: &str = "exo:allow-secret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nivel {
    A,
    B,
}

#[derive(Debug, Clone)]
pub struct Hallazgo {
    pub regla: &'static str,
    pub nivel: Nivel,
    /// 1-based.
    pub linea: usize,
    pub muestra: String,
}

#[derive(Debug, Default)]
pub struct Escaneo {
    pub hallazgos: Vec<Hallazgo>,
    /// Líneas que habrían dado hallazgo y la marca silenció.
    pub permitidas: usize,
}

/// `\b` ASCII en los dos extremos: sin él casaría dentro de base64 o de un
/// hash; ASCII y no Unicode para que una letra CJK o `ñ` pegada no esconda la clave.
static PREFIJOS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "github-token",
            r"(?-u:\b)(?:gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{82})(?-u:\b)",
        ),
        ("gitlab-token", r"(?-u:\b)glpat-[A-Za-z0-9_-]{20,}"),
        ("slack-token", r"(?-u:\b)xox[bp]-[A-Za-z0-9-]{10,}"),
        ("aws-access-key", r"(?-u:\b)AKIA[A-Z0-9]{16}(?-u:\b)"),
        ("sk-key", r"(?-u:\b)sk-[A-Za-z0-9_-]{20,}"),
    ]
    .into_iter()
    .map(|(n, r)| (n, Regex::new(r).expect("regex de prefijo válida")))
    .collect()
});

static PEM_CABECERA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----").expect("regex PEM válida")
});
static BASE64_LINEA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9+/=]{20,}$").expect("regex base64 válida"));
static URL_CREDENCIALES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z][a-z0-9+.-]*://([^\s/:@]+):([^\s/@]{3,})@")
        .expect("regex de URL válida")
});
static BEARER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bBearer\s+([A-Za-z0-9._~+/=-]{20,})").expect("regex bearer válida")
});
/// Referencia a una variable (`$VAR`, `${VAR}`, `%VAR%`): la forma correcta de documentar
/// dónde va el secreto, no el secreto. Sin llaves, solo en mayúsculas (convención de variable
/// de entorno): `$uperS3cretPw2024` o `%Pr0dPass%` son contraseñas que empiezan por `$`/`%`.
static REFERENCIA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\$[A-Z_][A-Z0-9_]*|\$\{[A-Za-z_][A-Za-z0-9_]*\}|%[A-Z_][A-Z0-9_]*%)$")
        .expect("regex de referencia válida")
});
/// Placeholder: `<TOKEN>`/`<your-token>` o palabras en mayúsculas unidas por `_`, siempre sin
/// dígitos (`YOUR_API_KEY_HERE`). Con dígitos (`PROD_DB_PASS_2024`) puede ser una contraseña real.
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:<[A-Za-z][A-Za-z_-]*>|[A-Z]+(?:_[A-Z]+)+)$")
        .expect("regex de placeholder válida")
});
/// Contraseñas de juguete de la documentación (`postgres://user:password@localhost`).
const CONTRASENAS_DE_JUGUETE: &[&str] = &["password", "pass", "secret", "changeme", "example"];
/// Palabras que dicen que unos dígitos separados son una tarjeta. Sin ellas, «4096 1024 2048
/// 5121» que pasa Luhn por azar es nivel B; una tarjeta contigua sigue en A sin contexto.
static CONTEXTO_TARJETA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)card|tarjeta|visa|mastercard|amex|cr[eé]dito|credit|pago|payment|\bpan\b|\bcc\b|cvv",
    )
    .expect("regex de contexto de tarjeta válida")
});
static JWT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\b)eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}")
        .expect("regex JWT válida")
});
static DIGITOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+").expect("regex válida"));
static ASIGNACION: LazyLock<Regex> = LazyLock::new(|| {
    // La clave puede ir entre comillas (JSON) o ser un flag de CLI (`--password valor`).
    Regex::new(
        r#"(?i)(?:(?:password|passwd|secret|token|api[_-]?key)\w*["']?\s*[:=]|--(?:password|passwd|secret|token|api[_-]?key)\w*(?:\s*=|\s+))\s*["']?([A-Za-z0-9_+/=.-]{16,})"#,
    )
    .expect("regex de asignación válida")
});

/// Palabras que NOMBRAN una credencial, en castellano e inglés. Raíces sin frontera a
/// propósito (`DB_PASSWORD`, `tokens`, `secretos`); `key` y `pwd` solo como palabra suelta.
static NOMBRE_CREDENCIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)contrase(?:ñ|n\u{303}?)a|password|passwd|passphrase|credencial|credential|secret|token|clave|apikey|(?:^|[^\p{L}\p{N}])(?:keys?|pwd)(?:$|[^\p{L}\p{N}])",
    )
    .expect("regex de nombre de credencial válida")
});

/// Bordes que la prosa pega a una palabra: comillas, paréntesis, puntuación de frase.
const BORDES: &[char] = &[
    '"', '\'', '`', '´', '“', '”', '‘', '’', '«', '»', '(', ')', '[', ']', '{', '}', '<', '>', ',',
    '.', ';', ':', '!', '?', '¡', '¿', '*', '_', '-', '=',
];
const SIMBOLOS_DE_VALOR: &[char] = &[
    '@', '#', '$', '%', '^', '&', '*', '+', '=', '~', '|', '\\', '!', '?',
];
/// Medido sobre 17.815 líneas reales de este repo (asuntos, cuerpos de commit y docs): con 6
/// caen 34 (0,19 %) y con 8, 28; bajar a 6 cubre valores cortos por 6 líneas.
const VALOR_MIN_CHARS: usize = 6;

/// Una palabra de >= 6 caracteres que mezcla letras con dígitos o símbolos de contraseña.
fn candidato_a_valor(palabra: &str) -> bool {
    let p = palabra.trim_matches(BORDES);
    p.chars().count() >= VALOR_MIN_CHARS
        && p.chars().any(char::is_alphabetic)
        && p.chars()
            .any(|c| c.is_ascii_digit() || SIMBOLOS_DE_VALOR.contains(&c))
}

/// Prosa que nombra una credencial y trae, en la misma línea, un candidato a su valor:
/// «la contraseña de staging es Hunter2Secreto99». No es una regla de `escanea`: el gate de
/// escritura de la KB revisa notas con autor y esto daría ruido en cualquier línea que hable
/// de tokens y cite un modelo o una versión. Es para texto sin revisar (`captura::filtra`),
/// donde perder una línea de más cuesta menos que repartir una credencial.
///
/// Es un detector, no una prueba: lo que no ve (un valor corto, solo de dígitos, o solo de
/// letras sin guiones) pasa. Por eso la entrega de apuntes no confía en él para el `cierre`.
pub fn prosa_con_credencial(linea: &str) -> bool {
    let nombra = NOMBRE_CREDENCIAL.is_match(linea);
    linea
        .split_whitespace()
        .any(|p| nombra && (candidato_a_valor(p) || frase_de_paso(p)))
}

/// Palabras unidas por guiones, solo letras (`correct-horse-battery`): >= 12 caracteres y al
/// menos dos separadores.
fn frase_de_paso(palabra: &str) -> bool {
    let p = palabra.trim_matches(BORDES);
    p.chars().count() >= 12
        && p.chars().filter(|c| matches!(c, '-' | '_')).count() >= 2
        && p.chars()
            .all(|c| c.is_alphabetic() || matches!(c, '-' | '_'))
}

pub fn escanea(texto: &str) -> Escaneo {
    let lineas: Vec<&str> = texto.lines().collect();
    let mut e = Escaneo::default();
    for (i, linea) in lineas.iter().enumerate() {
        let mut hs = escanea_linea(linea, lineas.get(i + 1).copied(), i + 1);
        if hs.is_empty() {
            continue;
        }
        if linea.contains(MARCA_PERMITE) {
            e.permitidas += 1;
        } else {
            e.hallazgos.append(&mut hs);
        }
    }
    e
}

fn escanea_linea(l: &str, siguiente: Option<&str>, n: usize) -> Vec<Hallazgo> {
    let mut hs = Vec::new();
    let push = |hs: &mut Vec<Hallazgo>, regla, nivel, muestra| {
        hs.push(Hallazgo {
            regla,
            nivel,
            linea: n,
            muestra,
        })
    };
    for (regla, re) in PREFIJOS.iter() {
        for m in re.find_iter(l) {
            // Una clave real mezcla mayúsculas o dígitos; `sk-learn-…` es prosa.
            if *regla == "sk-key"
                && !m.as_str()[3..]
                    .bytes()
                    .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                continue;
            }
            push(&mut hs, regla, Nivel::A, enmascara(m.as_str()));
        }
    }
    // Un PEM solo cuenta con cuerpo: la cabecera suelta es prosa que la cita.
    if PEM_CABECERA.is_match(l) && siguiente.is_some_and(|s| BASE64_LINEA.is_match(s.trim())) {
        push(&mut hs, "private-key", Nivel::A, "private-key".to_string());
    }
    for c in URL_CREDENCIALES.captures_iter(l) {
        let (usuario, clave) = (&c[1], &c[2]);
        let juguete = clave.eq_ignore_ascii_case(usuario)
            || CONTRASENAS_DE_JUGUETE
                .iter()
                .any(|j| clave.eq_ignore_ascii_case(j));
        if !juguete && !es_valor_trivial(clave) {
            push(
                &mut hs,
                "url-credentials",
                Nivel::A,
                "url-credentials".to_string(),
            );
        }
    }
    let bearer = BEARER.captures_iter(l).any(|c| !es_valor_trivial(&c[1]));
    if bearer || JWT.is_match(l) {
        push(&mut hs, "bearer-jwt", Nivel::A, "bearer-jwt".to_string());
    }
    let contexto = CONTEXTO_TARJETA.is_match(l);
    for separada in tarjetas(l) {
        let nivel = if separada && !contexto {
            Nivel::B
        } else {
            Nivel::A
        };
        push(&mut hs, "card-number", nivel, "card-number".to_string());
    }
    // Con un nivel A en la línea, el B sería el mismo secreto dicho dos veces.
    if !hs.iter().any(|h| h.nivel == Nivel::A) {
        for c in ASIGNACION.captures_iter(l) {
            if !es_valor_trivial(&c[1]) {
                push(
                    &mut hs,
                    "generic-assignment",
                    Nivel::B,
                    "generic-assignment".into(),
                );
            }
        }
    }
    hs
}

/// Reglas de prefijo (forma inequívoca de clave): las únicas que el guard del harness deniega.
pub fn es_prefijo(regla: &str) -> bool {
    regla == "private-key" || PREFIJOS.iter().any(|(n, _)| *n == regla)
}

/// El texto con cada línea que `escanea` marca en nivel A (con o sin la marca de escape)
/// sustituida por `[redactado: <reglas>]`, el valor de cada asignación de nivel B por `***`, y cada bloque PEM de BEGIN a END entero. Para lo
/// que se registra (reflex-log, journal): un comando con un secreto no deja el valor en disco
/// aunque otro guard lo anote entero. Pierde la línea, no solo el valor: el log no es sitio
/// para reconstruir el comando.
pub fn redacta(texto: &str) -> String {
    let lineas: Vec<&str> = texto.lines().collect();
    let mut salida = Vec::with_capacity(lineas.len());
    let mut en_pem = false;
    for (i, l) in lineas.iter().enumerate() {
        if PEM_CABECERA.is_match(l) {
            en_pem = true;
        }
        if en_pem {
            salida.push("[redactado: private-key]".to_string());
            en_pem = !l.contains("-----END");
            continue;
        }
        let hs = escanea_linea(l, lineas.get(i + 1).copied(), i + 1);
        if hs.is_empty() {
            salida.push(l.to_string());
        } else if hs.iter().all(|h| h.regla == "generic-assignment") {
            // Una asignación: basta el valor, y el resto del comando sigue
            // legible para quien lee el journal (verify busca ahí el `cargo test`).
            salida.push(
                ASIGNACION
                    .replace_all(l, |c: &regex::Captures| {
                        let v = c.get(1).expect("grupo 1");
                        let base = c.get(0).expect("grupo 0").start();
                        let todo = &c[0];
                        format!(
                            "{}***{}",
                            &todo[..v.start() - base],
                            &todo[v.end() - base..]
                        )
                    })
                    .into_owned(),
            );
        } else {
            let mut reglas: Vec<&str> = hs.iter().map(|h| h.regla).collect();
            reglas.dedup();
            salida.push(format!("[redactado: {}]", reglas.join(", ")));
        }
    }
    salida.join("\n")
}

fn enmascara(valor: &str) -> String {
    let cabeza: String = valor.chars().take(4).collect();
    format!("{cabeza}…({})", valor.chars().count())
}

/// Hash (hex ≥ 32), UUID, cadena de ≤ 2 símbolos distintos (`xxxxxxxx`), referencia a una
/// variable o placeholder (issue 330).
fn es_valor_trivial(v: &str) -> bool {
    if REFERENCIA.is_match(v) || PLACEHOLDER.is_match(v) {
        return true;
    }
    let mut distintos: Vec<char> = v.chars().collect();
    distintos.sort_unstable();
    distintos.dedup();
    let hex = v.len() >= 32 && v.chars().all(|c| c.is_ascii_hexdigit());
    let uuid = v.len() == 36
        && v.char_indices().all(|(i, c)| {
            matches!(i, 8 | 13 | 18 | 23) == (c == '-') && (c == '-' || c.is_ascii_hexdigit())
        });
    hex || uuid || distintos.len() <= 2
}

/// Runs de dígitos separados por un único espacio o guion, en cualquier
/// subventana de runs: «pedido 12 4111 1111 1111 1111» no esconde la tarjeta.
/// Un run pegado a alfanumérico, o precedido de `.`/`,` (mantisa de un
/// float), no es candidato. Por cada tarjeta, si sus dígitos iban separados.
fn tarjetas(l: &str) -> Vec<bool> {
    let runs: Vec<(usize, usize)> = DIGITOS.find_iter(l).map(|m| (m.start(), m.end())).collect();
    let b = l.as_bytes();
    let mut n = Vec::new();
    let mut i = 0;
    while i < runs.len() {
        let mut digitos = String::new();
        let mut hallada = None;
        for j in i..runs.len() {
            if j > i && !(runs[j].0 == runs[j - 1].1 + 1 && matches!(b[runs[j - 1].1], b' ' | b'-'))
            {
                break;
            }
            digitos.push_str(&l[runs[j].0..runs[j].1]);
            if digitos.len() > 19 {
                break;
            }
            if es_tarjeta(&digitos) && borde_ok(l, runs[i].0, runs[j].1) {
                hallada = Some(j);
                break;
            }
        }
        match hallada {
            Some(j) => {
                // `406 4111111111111111`: la ventana empieza en el 406, pero la tarjeta es
                // contigua. Solo es «separada» si ningún run suyo es una tarjeta por sí solo.
                let sola = (i..=j).any(|k| {
                    es_tarjeta(&l[runs[k].0..runs[k].1]) && borde_ok(l, runs[k].0, runs[k].1)
                });
                n.push(j > i && !sola);
                i = j + 1;
            }
            None => i += 1,
        }
    }
    n
}

fn borde_ok(l: &str, ini: usize, fin: usize) -> bool {
    let antes = l[..ini].chars().next_back();
    if antes.is_some_and(|c| c.is_ascii_alphanumeric() || c == '.' || c == ',') {
        return false;
    }
    let mut despues = l[fin..].chars();
    match despues.next() {
        Some(c) if c.is_ascii_alphanumeric() => false,
        Some('.' | ',') => !despues.next().is_some_and(|c| c.is_ascii_digit()),
        _ => true,
    }
}

fn es_tarjeta(d: &str) -> bool {
    iin_y_largo_ok(d) && luhn(d)
}

fn iin_y_largo_ok(d: &str) -> bool {
    let n = d.len();
    if n < 13 {
        return false;
    }
    let pref = |k: usize| d[..k].parse::<u32>().unwrap_or(0);
    if d.starts_with('4') {
        matches!(n, 13 | 16 | 19)
    } else if (51..=55).contains(&pref(2)) || (2221..=2720).contains(&pref(4)) {
        n == 16
    } else if matches!(pref(2), 34 | 37) {
        n == 15
    } else if pref(4) == 6011 || pref(2) == 65 {
        (16..=19).contains(&n)
    } else {
        false
    }
}

fn luhn(d: &str) -> bool {
    let suma: u32 = d
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, c)| {
            let x = u32::from(c - b'0');
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 { y - 9 } else { y }
            } else {
                x
            }
        })
        .sum();
    suma.is_multiple_of(10)
}
