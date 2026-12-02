//! Comparación léxica de rutas entre formas Windows y POSIX, sin tocar disco.

fn es_unidad(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// `/c/x` y `/mnt/c/x` -> `c:/x`; cualquier otra forma queda igual.
fn a_unidad(s: &str) -> String {
    let resto = s.strip_prefix("/mnt/").or_else(|| s.strip_prefix('/'));
    if let Some(r) = resto
        && let [d, rest @ ..] = r.as_bytes()
        && d.is_ascii_alphabetic()
        && (rest.is_empty() || rest[0] == b'/')
    {
        return format!("{}:{}", *d as char, &r[1..]);
    }
    s.to_string()
}

/// Ruta comparable: barras hacia delante, `.`/`..` resueltos léxicamente, sin barra final,
/// en minúsculas si lleva unidad (NTFS no distingue). Una ruta relativa se resuelve contra
/// `cwd`. `windows` activa la conversión `/c/x`, `/mnt/c/x` -> `c:/x`: debe ser `true`
/// solo cuando la raíz con la que se compara es una ruta de unidad.
pub fn normaliza(p: &str, cwd: &str, windows: bool) -> String {
    let mut s = p.replace('\\', "/");
    if !s.starts_with('/') && !es_unidad(&s) && !cwd.is_empty() {
        s = format!("{}/{s}", cwd.replace('\\', "/"));
    }
    if windows {
        s = a_unidad(&s);
    }
    let unidad = es_unidad(&s);
    let (prefijo, resto) = if unidad {
        s.split_at(2)
    } else {
        ("", s.as_str())
    };
    let absoluta = resto.starts_with('/');
    let mut partes: Vec<&str> = Vec::new();
    for c in resto.split('/') {
        match c {
            "" | "." => {}
            ".." => match partes.last() {
                Some(&u) if u != ".." => {
                    partes.pop();
                }
                _ if absoluta => {}
                _ => partes.push(".."),
            },
            _ => partes.push(c),
        }
    }
    let mut out = format!(
        "{prefijo}{}{}",
        if absoluta { "/" } else { "" },
        partes.join("/")
    );
    if unidad {
        out = out.to_lowercase();
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// `ruta` es `raiz` o cuelga de ella. `cwd` resuelve las rutas relativas.
pub fn bajo(raiz: &str, ruta: &str, cwd: &str) -> bool {
    let windows = es_unidad(&raiz.replace('\\', "/"));
    let (r, k) = (normaliza(ruta, cwd, windows), normaliza(raiz, "", windows));
    r == k || r.strip_prefix(&k).is_some_and(|x| x.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puntos_se_resuelven_sin_disco() {
        assert!(!bajo("C:/kb", "C:/kb/../x", ""));
        assert!(bajo("C:/kb", "C:/kb/a/../b.md", ""));
        assert!(bajo("C:/kb", "C:/kb/./b.md", ""));
    }

    #[test]
    fn relativa_se_resuelve_contra_cwd() {
        assert!(bajo("C:/kb", "projects/a.md", "C:/kb"));
        assert!(bajo("C:/kb", r"projects\a.md", r"C:\kb"));
        assert!(!bajo("C:/kb", "../a.md", "C:/kb"));
        assert!(!bajo("C:/kb", "projects/a.md", "C:/otra"));
        assert!(bajo("C:/kb", "../kb/a.md", "C:/kb"));
    }

    #[test]
    fn formas_windows_con_raiz_de_unidad() {
        assert!(bajo("C:/kb", "/c/kb/a.md", ""));
        assert!(bajo("C:/kb", "/mnt/c/kb/a.md", ""));
        assert!(bajo(r"C:\KB", r"c:\kb\a.md", ""));
        assert!(!bajo("C:/kb", "/c/kbx/a.md", ""));
    }

    #[test]
    fn linux_no_convierte_a_unidad() {
        assert!(bajo("/h/kb", "/h/kb/a.md", ""));
        assert!(!bajo("/h/kb", "h:/kb/a.md", ""));
        assert_eq!(normaliza("/h/kb/a.md", "", false), "/h/kb/a.md");
        assert!(!bajo("/h/kb", "/h/kb/../x", ""));
    }
}
