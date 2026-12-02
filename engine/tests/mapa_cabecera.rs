//! Mapa de la KB: lectura de cabecera, prioridad al omitir y notas con CRLF, BOM o bytes inválidos.

use exo::mapa::{Omitido, genera_mapa, genera_mapa_o_motivo};
use std::path::Path;

fn escribe(kb: &Path, rel: &str, bytes: &[u8]) {
    let p = kb.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn nota(kb: &Path, rel: &str, titulo: &str, cuerpo: &str) {
    escribe(
        kb,
        rel,
        format!("---\ntitle: {titulo}\ntier: stable\n---\n{cuerpo}\n").as_bytes(),
    );
}

#[test]
fn crlf_y_cr_doble_dan_gancho_del_cuerpo() {
    let kb = tempfile::tempdir().unwrap();
    escribe(
        kb.path(),
        "core/a.md",
        b"---\r\ntitle: A\r\ntier: core\r\n---\r\n# Cab\r\n\r\nGancho crlf. Resto.\r\n",
    );
    escribe(
        kb.path(),
        "core/b.md",
        b"---\r\r\ntitle: B\r\ntier: core\r\r\n---\r\r\nGancho doble cr.\r\n",
    );
    let b = genera_mapa(kb.path(), 4000).unwrap().unwrap().bloque;
    assert!(b.contains("- A — Gancho crlf. · core/a.md"), "{b}");
    assert!(b.contains("- B — Gancho doble cr. · core/b.md"), "{b}");
}

#[test]
fn nota_con_bom_se_salta_como_el_resto_de_comandos() {
    let kb = tempfile::tempdir().unwrap();
    escribe(
        kb.path(),
        "core/bom.md",
        "\u{feff}---\ntitle: Bom\ntier: core\n---\ncuerpo\n".as_bytes(),
    );
    nota(kb.path(), "core/ok.md", "Ok", "Cuerpo.");
    let m = genera_mapa(kb.path(), 4000).unwrap().unwrap();
    assert_eq!(m.notas, 1, "{}", m.bloque);
    assert!(!m.bloque.contains("Bom"));
}

#[test]
fn utf8_invalido_en_el_cuerpo_no_salta_la_nota() {
    let kb = tempfile::tempdir().unwrap();
    let mut b = b"---\ntitle: Raro\ntier: stable\n---\nGancho \xff\xfe con basura.\n".to_vec();
    b.extend_from_slice(&[0xC3; 20_000]);
    escribe(kb.path(), "projects/raro.md", &b);
    let m = genera_mapa(kb.path(), 4000).unwrap().unwrap();
    assert_eq!(m.notas, 1);
    assert_eq!(m.saltadas, 0);
    assert!(m.bloque.contains("- Raro — Gancho"), "{}", m.bloque);
}

#[test]
fn comillas_en_titulo_y_gancho_se_quitan() {
    let kb = tempfile::tempdir().unwrap();
    escribe(
        kb.path(),
        "core/q.md",
        b"---\ntitle: 'Con comillas'\ntier: core\ndescription: \"Gancho citado\"\n---\nx\n",
    );
    let b = genera_mapa(kb.path(), 4000).unwrap().unwrap().bloque;
    assert!(b.contains("- Con comillas — Gancho citado"), "{b}");
}

#[test]
fn al_omitir_sobreviven_core_y_projects_antes_que_learnings_y_resto() {
    let kb = tempfile::tempdir().unwrap();
    nota(kb.path(), "core/c.md", "Core", "g");
    for i in 0..3 {
        nota(
            kb.path(),
            &format!("projects/p{i}.md"),
            &format!("P{i}"),
            "g",
        );
        nota(
            kb.path(),
            &format!("learnings/l{i}.md"),
            &format!("L{i}"),
            "g",
        );
    }
    nota(kb.path(), "suelta.md", "Suelta", "g");
    let todo = genera_mapa(kb.path(), 100_000).unwrap().unwrap();
    assert_eq!(todo.notas, 8);
    let solo_titulos = todo.bloque.len();
    // Cabe core + projects (4 notas) pero no el resto: se busca el cap por tanteo.
    let mut cap = solo_titulos;
    let m = loop {
        let m = genera_mapa(kb.path(), cap).unwrap().unwrap();
        if m.bloque.contains("notas más") && m.bloque.matches("\n- ").count() == 4 {
            break m;
        }
        cap -= 1;
        assert!(cap > 0, "no hay cap con exactamente 4 notas visibles");
    };
    assert!(m.bloque.len() <= cap);
    for dentro in ["Core", "P0", "P1", "P2"] {
        assert!(m.bloque.contains(&format!("- {dentro}")), "{}", m.bloque);
    }
    for fuera in ["L0", "L1", "L2", "Suelta"] {
        assert!(!m.bloque.contains(&format!("- {fuera}")), "{}", m.bloque);
    }
    // El orden de presentación sigue siendo el alfabético por carpeta.
    assert!(m.bloque.find("### core/") < m.bloque.find("### projects/"));
}

#[test]
fn cap_diminuto_da_motivo_y_sin_notas_otro() {
    let kb = tempfile::tempdir().unwrap();
    nota(kb.path(), "core/c.md", "Core", "g");
    nota(kb.path(), "core/d.md", "Dore", "g");
    assert_eq!(
        genera_mapa_o_motivo(kb.path(), 10).unwrap().unwrap_err(),
        Omitido::CapDiminuto
    );
    let vacia = tempfile::tempdir().unwrap();
    assert_eq!(
        genera_mapa_o_motivo(vacia.path(), 4000)
            .unwrap()
            .unwrap_err(),
        Omitido::SinNotas
    );
}

#[test]
fn la_busqueda_binaria_da_el_gancho_mas_largo_que_cabe() {
    let kb = tempfile::tempdir().unwrap();
    for i in 0..12 {
        nota(
            kb.path(),
            &format!("projects/p{i:02}.md"),
            &format!("P{i:02}"),
            &"g".repeat(85),
        );
    }
    let completo = genera_mapa(kb.path(), 100_000)
        .unwrap()
        .unwrap()
        .bloque
        .len();
    for cap in (0..completo).rev().step_by(7) {
        let Some(m) = genera_mapa(kb.path(), cap).unwrap() else {
            continue;
        };
        assert!(m.bloque.len() <= cap, "{} > {cap}", m.bloque.len());
        if m.bloque.contains("notas más") {
            continue;
        }
        // Con ganchos (g >= 1) y sin omitir notas: un carácter más en cada una no cabría.
        let con_gancho = m
            .bloque
            .lines()
            .any(|l| l.starts_with("- P00") && l.contains(" — "));
        let con_mas = m.bloque.len() + 12;
        if con_gancho && m.truncado {
            assert!(
                con_mas > cap,
                "cap={cap} len={} podía llevar más gancho",
                m.bloque.len()
            );
        }
    }
}
