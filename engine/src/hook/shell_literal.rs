//! Quita de un comando de shell el texto que no se ejecuta, para que un guard que busca
//! comandos no tome por uno lo que solo se cita (un brief, un mensaje de commit).
//!
//! No es un parser completo. Si algo queda sin cerrar devuelve `None` y quien llama usa el
//! comando entero: ante la duda, se pregunta de más. Se escapa un script escrito con heredoc y
//! ejecutado después (`cat > x.sh <<'EOF' …; bash x.sh`).

/// Ocupa el sitio de un carácter citado con significado para el shell.
pub const CITADO: char = '\u{2}';

/// Quienes ejecutan el texto que reciben como argumento o por la entrada.
const EJECUTAN: &[&str] = &[
    "sh", "bash", "zsh", "dash", "ksh", "eval", "trap", "ssh", "su", "watch", "parallel",
];

#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    /// Comandos: el nivel de arriba, `$(…)`, `(…)`.
    Codigo,
    Backtick,
    /// Comillas dobles; `ejecuta` si las recibe alguien de `EJECUTAN`.
    Dobles {
        ejecuta: bool,
    },
    /// Cuerpo de un heredoc sin comillas: literal, salvo sus sustituciones.
    Cuerpo,
}

struct Heredoc {
    fin: String,
    tabs: bool,
    literal: bool,
}

fn ejecuta(linea: &[char]) -> bool {
    let s: String = linea.iter().collect();
    s.split(|c: char| c.is_whitespace() || ";|&()<>\"'`".contains(c))
        .any(|t| EJECUTAN.contains(&t.rsplit('/').next().unwrap_or(t)))
}

/// `ejecuta` sobre texto ya limpio: las citas que nadie ejecuta ya no están, así que un título
/// que nombra `bash` no cuenta.
fn ejecuta_limpio(s: &str) -> bool {
    ejecuta(&s.chars().collect::<Vec<_>>())
}

fn cita(c: char) -> char {
    if ";|&\n()`$".contains(c) { CITADO } else { c }
}

/// `<<[-] palabra` a partir de `i` (ya pasado `<<`): el heredoc y dónde sigue el comando.
fn lee_heredoc(s: &[char], mut i: usize) -> Option<(Heredoc, usize)> {
    let tabs = s.get(i) == Some(&'-');
    i += usize::from(tabs);
    while matches!(s.get(i), Some(' ' | '\t')) {
        i += 1;
    }
    let ini = i;
    while s
        .get(i)
        .is_some_and(|c| !c.is_whitespace() && !";|&()<>".contains(*c))
    {
        i += 1;
    }
    let palabra: String = s[ini..i].iter().collect();
    let fin: String = palabra.chars().filter(|c| !"'\"\\".contains(*c)).collect();
    let literal = fin != palabra;
    (!fin.is_empty()).then_some((Heredoc { fin, tabs, literal }, i))
}

/// El comando sin su texto literal, o `None` si queda algo sin cerrar.
pub fn sin_texto_literal(cmd: &str) -> Option<String> {
    let s: Vec<char> = cmd.chars().collect();
    limpia(&s, Ctx::Codigo, false)
}

/// Como `sin_texto_literal`, pero todo texto citado desaparece de su sitio (quedan sus
/// comillas): el que nadie ejecuta se pierde y el que recibe un shell (`bash -c "…"`) va al
/// final, en líneas propias. Una continuación de línea se une. Lo que queda son los comandos
/// y sus argumentos sin citar. Para quien casa una regex contra cada comando y no quiere que
/// salte por un mensaje de commit o un `echo`.
pub fn sin_citas(cmd: &str) -> Option<String> {
    let s: Vec<char> = cmd.chars().collect();
    limpia(&s, Ctx::Codigo, true)
}

fn limpia(s: &[char], base: Ctx, omite: bool) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut pila = vec![base];
    let mut pendientes: Vec<Heredoc> = vec![];
    // Inicio de la línea (para los heredocs) y del comando en curso (para las comillas).
    let (mut linea, mut orden) = (0, 0);
    // Solo con `omite`: lo mismo sobre `out`, el texto que ejecuta un shell y, por cada cita
    // ejecutada abierta, dónde empieza en `out` y los inicios que restaurar al cerrarla.
    let (mut linea_out, mut orden_out) = (0, 0);
    let mut diferido = String::new();
    let mut abiertas: Vec<(usize, usize, usize)> = vec![];
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let sig = s.get(i + 1).copied();
        let ctx = *pila.last()?;
        if c == '\\' {
            if omite && sig == Some('\n') {
                // Continuación de línea: une el comando (también en lo que ejecuta un shell).
                if !matches!(ctx, Ctx::Dobles { ejecuta: false } | Ctx::Cuerpo) {
                    out.push(' ');
                }
            } else if ctx == Ctx::Codigo || ctx == Ctx::Backtick {
                out.push(c);
                out.extend(sig);
            } else if !omite || ctx == (Ctx::Dobles { ejecuta: true }) {
                out.extend(sig.map(cita));
            }
            i += 2;
            continue;
        }
        if c == '`' {
            if ctx == Ctx::Backtick {
                pila.pop();
            } else {
                pila.push(Ctx::Backtick);
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c == '$' && sig == Some('(') {
            pila.push(Ctx::Codigo);
            out.push_str("$(");
            i += 2;
            continue;
        }
        match ctx {
            Ctx::Dobles { ejecuta } => {
                if c == '"' {
                    pila.pop();
                    if omite && ejecuta {
                        let (corte, o, l) = abiertas.pop()?;
                        diferido.push_str(&out.split_off(corte));
                        diferido.push('\n');
                        (orden_out, linea_out) = (o, l);
                    }
                }
                if ejecuta {
                    out.push(c);
                } else if !omite || c == '"' {
                    out.push(cita(c));
                }
                i += 1;
                continue;
            }
            Ctx::Cuerpo => {
                if !omite {
                    out.push(cita(c));
                }
                i += 1;
                continue;
            }
            Ctx::Codigo | Ctx::Backtick => {}
        }
        match c {
            '\'' => {
                let escapes = i > 0 && s[i - 1] == '$';
                let mut j = i + 1;
                while *s.get(j)? != '\'' {
                    j += if escapes && s[j] == '\\' { 2 } else { 1 };
                }
                let dentro = &s[i + 1..j];
                if omite && ejecuta_limpio(out.get(orden_out..).unwrap_or("")) {
                    diferido.extend(dentro);
                    diferido.push('\n');
                }
                out.push(c);
                if !omite && ejecuta(&s[orden..i]) {
                    out.extend(dentro);
                } else if !omite {
                    out.extend(dentro.iter().map(|c| cita(*c)));
                }
                out.push(c);
                i = j + 1;
                continue;
            }
            '"' if omite => {
                let ejecuta = ejecuta_limpio(out.get(orden_out..).unwrap_or(""));
                pila.push(Ctx::Dobles { ejecuta });
                out.push(c);
                if ejecuta {
                    abiertas.push((out.len(), orden_out, linea_out));
                }
                i += 1;
                continue;
            }
            '"' => pila.push(Ctx::Dobles {
                ejecuta: ejecuta(&s[orden..i]),
            }),
            '#' if i == 0 || s[i - 1].is_whitespace() || ";|&(`".contains(s[i - 1]) => {
                while i < s.len() && s[i] != '\n' && !(ctx == Ctx::Backtick && s[i] == '`') {
                    i += 1;
                }
                continue;
            }
            '(' => pila.push(Ctx::Codigo),
            ')' if ctx == Ctx::Codigo && pila.len() > 1 => {
                pila.pop();
            }
            '<' if s[i..].starts_with(&['<', '<', '<']) => {
                out.push_str("<<<");
                i += 3;
                continue;
            }
            '<' if sig == Some('<') => {
                let (h, sigue) = lee_heredoc(s, i + 2)?;
                pendientes.push(h);
                i = sigue;
                continue;
            }
            ';' | '|' | '&' => (orden, orden_out) = (i + 1, out.len() + 1),
            '\n' => {
                let se_ejecuta = if omite {
                    ejecuta_limpio(out.get(linea_out..).unwrap_or(""))
                } else {
                    ejecuta(&s[linea..i])
                };
                out.push(c);
                i += 1;
                for h in pendientes.drain(..) {
                    let (cuerpo, sigue) = lee_cuerpo(s, i, &h)?;
                    i = sigue;
                    if se_ejecuta {
                        out.extend(cuerpo);
                        out.push('\n');
                    } else if !h.literal {
                        // El marcador evita que el cuerpo empiece en posición de comando.
                        out.push(CITADO);
                        out.push_str(&limpia(cuerpo, Ctx::Cuerpo, omite)?);
                        out.push('\n');
                    }
                }
                (linea, orden) = (i, i);
                (linea_out, orden_out) = (out.len(), out.len());
                continue;
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    if !diferido.is_empty() {
        out.push('\n');
        out.push_str(&diferido);
    }
    (pila.len() == 1 && pendientes.is_empty()).then_some(out)
}

/// El cuerpo de `h` desde `ini` y la posición tras su línea de cierre.
fn lee_cuerpo<'a>(s: &'a [char], ini: usize, h: &Heredoc) -> Option<(&'a [char], usize)> {
    let mut i = ini;
    while i < s.len() {
        let fin = s[i..]
            .iter()
            .position(|c| *c == '\n')
            .map_or(s.len(), |n| i + n);
        let l: String = s[i..fin].iter().collect();
        let l = if h.tabs {
            l.trim_start_matches('\t')
        } else {
            &l
        };
        if l.trim_end_matches('\r') == h.fin {
            return Some((&s[ini..i], (fin + 1).min(s.len())));
        }
        i = fin + 1;
    }
    None
}
