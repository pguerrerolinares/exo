//! Mapa de la KB (spec kb-uso-forzado §3.1): una línea por nota `core|stable`
//! fuera de `archive/`, agrupada por carpeta, con cap propio.

use exo::mapa::genera_mapa;
use std::path::Path;

fn nota(kb: &Path, rel: &str, fm: &str, cuerpo: &str) {
    let p = kb.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, format!("---\n{fm}---\n{cuerpo}\n")).unwrap();
}

fn kb_base() -> tempfile::TempDir {
    let kb = tempfile::tempdir().unwrap();
    let k = kb.path();
    nota(
        k,
        "projects/zeta.md",
        "title: Zeta\ntier: stable\ndescription: Gancho de zeta\n",
        "# Zeta\nCuerpo ignorado.",
    );
    nota(
        k,
        "projects/alfa.md",
        "title: Alfa\ntier: stable\n",
        "# Cabecera\n\nPrimera frase de alfa. Segunda frase que no sale.",
    );
    nota(
        k,
        "core/core-index.md",
        "title: Índice\ntier: core\n",
        "Contrato.",
    );
    nota(
        k,
        "learnings/l.md",
        "tier: stable\n",
        "Sin título ni gancho propio",
    );
    nota(
        k,
        "log/bitacora.md",
        "title: Bitácora\ntier: log\n",
        "append",
    );
    nota(
        k,
        "archive/viejo.md",
        "title: Viejo\ntier: stable\n",
        "retirada",
    );
    nota(
        k,
        "core/_template.md",
        "title: Plantilla\ntier: stable\n",
        "molde",
    );
    nota(k, "sin-tier.md", "title: Sin tier\n", "nada");
    kb
}

#[test]
fn orden_por_carpeta_y_ruta_con_gancho_de_description_o_cuerpo() {
    let kb = kb_base();
    let m = genera_mapa(kb.path(), 4000).unwrap().unwrap();
    let raiz = kb.path().to_string_lossy().replace('\\', "/");
    let esperado = format!(
        "\
## Mapa de la KB
Es un índice, no el contenido: antes de afirmar algo de una nota, ábrela o lanza `exo search`.
Raíz: `{raiz}`; las rutas de abajo son relativas a ella.
Ruta = `<carpeta>/<título>.md` salvo que se indique otra; ábrela con Read.

### core/
- Índice — Contrato. · core/core-index.md

### learnings/
- l — Sin título ni gancho propio

### projects/
- Alfa — Primera frase de alfa. · projects/alfa.md
- Zeta — Gancho de zeta · projects/zeta.md
"
    );
    assert_eq!(m.bloque, esperado);
    assert_eq!(m.notas, 4);
    assert!(!m.truncado);
}

#[test]
fn excluye_archive_template_log_y_sin_tier() {
    let kb = kb_base();
    let b = genera_mapa(kb.path(), 4000).unwrap().unwrap().bloque;
    for fuera in ["Viejo", "Plantilla", "Bitácora", "Sin tier"] {
        assert!(!b.contains(fuera), "{fuera} no debe estar en:\n{b}");
    }
}

#[test]
fn gancho_se_recorta_a_90_caracteres() {
    let kb = tempfile::tempdir().unwrap();
    let largo = "x".repeat(200);
    nota(kb.path(), "core/a.md", "title: A\ntier: core\n", &largo);
    let b = genera_mapa(kb.path(), 4000).unwrap().unwrap().bloque;
    let linea = b.lines().find(|l| l.starts_with("- A")).unwrap();
    let gancho = linea
        .strip_prefix("- A — ")
        .unwrap()
        .strip_suffix(" · core/a.md")
        .unwrap();
    assert_eq!(gancho.chars().count(), 90, "{linea}");
    assert!(gancho.ends_with('…'));
}

#[test]
fn cap_recorta_ganchos_antes_que_lineas() {
    let kb = tempfile::tempdir().unwrap();
    for i in 0..10 {
        nota(
            kb.path(),
            &format!("projects/p{i:02}.md"),
            &format!("title: P{i:02}\ntier: stable\n"),
            &"g".repeat(80),
        );
    }
    let completo = genera_mapa(kb.path(), 100_000).unwrap().unwrap();
    assert!(!completo.truncado);
    let cap = completo.bloque.len() - 100;
    let m = genera_mapa(kb.path(), cap).unwrap().unwrap();
    assert!(m.truncado);
    assert!(m.bloque.len() <= cap, "{} > {cap}", m.bloque.len());
    assert_eq!(
        m.bloque.matches("\n- P").count(),
        10,
        "ninguna nota omitida"
    );
    assert!(!m.bloque.contains("notas más"));
}

#[test]
fn cap_ajustado_omite_notas_y_lo_dice_en_la_ultima_linea() {
    let kb = tempfile::tempdir().unwrap();
    for i in 0..10 {
        nota(
            kb.path(),
            &format!("projects/p{i:02}.md"),
            &format!("title: P{i:02}\ntier: stable\n"),
            "gancho",
        );
    }
    // 250 B para el resto del mapa, más la línea `Raíz:` (crece con la ruta del tempdir).
    let raiz = kb.path().to_string_lossy().replace('\\', "/");
    let cap = 250 + format!("Raíz: `{raiz}`; las rutas de abajo son relativas a ella.\n").len();
    let m = genera_mapa(kb.path(), cap).unwrap().unwrap();
    assert!(m.truncado);
    assert_eq!(m.notas, 10);
    assert!(m.bloque.len() <= cap, "{}", m.bloque.len());
    let visibles = m.bloque.matches("\n- P").count();
    assert!(visibles < 10 && visibles > 0, "{}", m.bloque);
    let ultima = m.bloque.trim_end().lines().last().unwrap();
    assert_eq!(
        ultima,
        format!("… y {} notas más: exo targets <tema>", 10 - visibles)
    );
    assert!(m.bloque.contains("- P00"), "se omite por el final");
}

#[test]
fn kb_sin_notas_elegibles_no_da_mapa() {
    let kb = tempfile::tempdir().unwrap();
    nota(kb.path(), "log/x.md", "tier: log\n", "x");
    assert_eq!(genera_mapa(kb.path(), 4000).unwrap(), None);
}

/// Sin la raíz, la ruta relativa del mapa no se puede abrir con Read desde el repo de un proyecto.
#[test]
fn la_raiz_sale_aunque_el_cap_omita_notas_y_cuenta_para_el_cap() {
    let kb = tempfile::tempdir().unwrap();
    for i in 0..20 {
        nota(
            kb.path(),
            &format!("projects/nota-{i:02}.md"),
            "tier: stable\n",
            "Un gancho cualquiera para ocupar sitio.",
        );
    }
    let raiz = format!("Raíz: `{}`", kb.path().to_string_lossy().replace('\\', "/"));
    let completo = genera_mapa(kb.path(), 100_000).unwrap().unwrap().bloque;
    assert_eq!(completo.matches(&raiz).count(), 1, "{completo}");
    let cap = completo.len() / 2;
    let m = genera_mapa(kb.path(), cap).unwrap().unwrap();
    assert!(m.truncado);
    assert!(m.bloque.len() <= cap, "{} > {cap}", m.bloque.len());
    assert!(m.bloque.contains(&raiz), "{}", m.bloque);
}
