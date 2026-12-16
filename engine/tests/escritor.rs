//! Oráculo del write-path (M4). El slug se verifica contra pares
//! `title`/`permalink` REALES de la KB de producción: son el contrato que ya
//! está en disco, no una convención inventada aquí.

use exo::escritor::{NuevaNota, Rechazo, escribe_append, escribe_nueva, slug};
use std::io::Write;

fn kb_falsa() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("projects")).unwrap();
    std::fs::create_dir_all(dir.path().join("log")).unwrap();
    dir
}

fn escribe_nota(dir: &tempfile::TempDir, rel: &str, contenido: &str) -> std::path::PathBuf {
    let ruta = dir.path().join(rel);
    if let Some(padre) = ruta.parent() {
        std::fs::create_dir_all(padre).unwrap();
    }
    let mut f = std::fs::File::create(&ruta).unwrap();
    f.write_all(contenido.as_bytes()).unwrap();
    ruta
}

// ---------------------------------------------------------------- slug

#[test]
fn slug_replica_los_permalinks_reales_de_la_kb() {
    // Pares extraídos de /home/paul/Documentos/proyectos/kb-demo.
    let casos = [
        (
            "exo — framework unificado de trabajo agéntico",
            "exo-framework-unificado-de-trabajo-agentico",
        ),
        (
            "kbx — explorador determinista de la KB (Go)",
            "kbx-explorador-determinista-de-la-kb-go",
        ),
        (
            "pguerrero.me — Hub personal / portfolio con Lab explorable de LLMs",
            "pguerrero.me-hub-personal-portfolio-con-lab-explorable-de-llms",
        ),
        ("core-index", "core-index"),
        ("agent-solve-it-bitacora", "agent-solve-it-bitacora"),
        ("Backlog — frentes abiertos", "backlog-frentes-abiertos"),
    ];
    for (titulo, esperado) in casos {
        assert_eq!(slug(titulo), esperado, "slug de {titulo:?}");
    }
}

#[test]
fn slug_conserva_el_punto_y_colapsa_lo_demas() {
    // El punto sobrevive (`pguerrero.me`); todo lo no alfanumérico colapsa a
    // un solo guion y nunca deja guiones en los extremos.
    assert_eq!(slug("a.b"), "a.b");
    assert_eq!(slug("  ¡hola,  mundo!  "), "hola-mundo");
    assert_eq!(slug("A___B"), "a-b");
    assert_eq!(slug("ñandú Ñ"), "nandu-n");
}

// ------------------------------------------------------- escribe_nueva

#[test]
fn nueva_genera_frontmatter_completo_y_ruta_correcta() {
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Proyecto Nuevo — de prueba",
        cuerpo: "cuerpo de la nota\n",
        tier: Some("stable"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    assert_eq!(esc.permalink, "kb-test/projects/proyecto-nuevo-de-prueba");
    assert_eq!(esc.ruta_rel, "projects/Proyecto Nuevo — de prueba.md");
    assert!(esc.creada);

    let escrito = std::fs::read_to_string(kb.path().join(&esc.ruta_rel)).unwrap();
    assert!(escrito.starts_with("---\n"), "debe abrir con frontmatter");
    assert!(escrito.contains("title: 'Proyecto Nuevo — de prueba'\n"));
    assert!(escrito.contains("type: note\n"));
    assert!(escrito.contains("permalink: 'kb-test/projects/proyecto-nuevo-de-prueba'\n"));
    assert!(escrito.contains("tier: stable\n"));
    assert!(escrito.ends_with("cuerpo de la nota\n"));
}

#[test]
fn nueva_respeta_el_frontmatter_que_ya_trae_el_cuerpo() {
    // M4-03: auto-completa lo que falta, JAMÁS pisa lo que el autor puso.
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Con Tags",
        cuerpo: "---\ntags:\n- uno\n- dos\ntype: research\n---\ncuerpo\n",
        tier: Some("log"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    let escrito = std::fs::read_to_string(kb.path().join(&esc.ruta_rel)).unwrap();
    assert!(escrito.contains("type: research\n"), "no pisa el type dado");
    assert!(escrito.contains("- uno\n"), "conserva tags del autor");
    assert!(escrito.contains("permalink: 'kb-test/projects/con-tags'\n"));
    assert!(
        !escrito.contains("type: note"),
        "no debe duplicar la clave type"
    );
    assert_eq!(
        esc.frontmatter_completado,
        vec!["permalink", "title", "tier"]
    );
}

#[test]
fn nueva_sin_tier_ni_tags_lo_declara_y_aun_asi_escribe() {
    // exo no inventa `tier` (decide el presupuesto) ni `tags` (semántica):
    // si faltan, la nota se escribe igual (un cierre no falla por metadatos)
    // pero la ausencia sale en el envelope. Antes salía muda y la prosa del
    // skill prometía que se auto-completaba.
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Sin Metadatos",
        cuerpo: "cuerpo\n",
        tier: None,
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    assert!(esc.creada);
    assert_eq!(esc.frontmatter_faltante, vec!["tier", "tags"]);
}

#[test]
fn nueva_completa_no_declara_nada_faltante() {
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Con Todo",
        cuerpo: "---\ntags:\n- uno\n---\ncuerpo\n",
        tier: Some("stable"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    assert!(esc.frontmatter_faltante.is_empty());
}

#[test]
fn nueva_jamas_pisa_una_nota_existente() {
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "projects/Ya Existe.md",
        "---\npermalink: x\n---\nviejo\n",
    );

    let err = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Ya Existe",
        cuerpo: "nuevo\n",
        tier: None,
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap_err();

    // Colisión de ruta = error duro (exit 1), NO un gate saltable: lo correcto
    // ahí es append o edit, nunca overwrite.
    assert!(!err.is::<Rechazo>(), "colisión no es gate, es error");
    let contenido = std::fs::read_to_string(kb.path().join("projects/Ya Existe.md")).unwrap();
    assert!(contenido.contains("viejo"), "el fichero no se toca");
}

#[test]
fn nueva_con_candidatas_duplicadas_rechaza_sin_escribir() {
    let kb = kb_falsa();
    let err = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Tema Repetido",
        cuerpo: "cuerpo\n",
        tier: None,
        dup_candidatas: &[("kb-test/projects/tema-repe".into(), 0.9)],
        forzado: false,
    })
    .unwrap_err();

    let rechazo = err.downcast_ref::<Rechazo>().expect("debe ser gate");
    assert!(matches!(rechazo, Rechazo::Duplicada { .. }));
    assert!(!kb.path().join("projects/Tema Repetido.md").exists());
}

// ------------------------------------------------------ escribe_append

#[test]
fn append_a_bitacora_no_relee_ni_reescribe_el_cuerpo() {
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "log/x-bitacora.md",
        "---\npermalink: kb-test/log/x-bitacora\ntier: log\n---\n# X\n\nentrada vieja\n",
    );

    let esc = escribe_append(
        kb.path(),
        "log/x-bitacora.md",
        "## 2026-08-18 — entrada nueva\n\nentrada nueva\n",
        false,
    )
    .unwrap();

    assert!(!esc.creada);
    let escrito = std::fs::read_to_string(kb.path().join("log/x-bitacora.md")).unwrap();
    assert!(escrito.contains("entrada vieja"), "no pierde lo anterior");
    assert!(escrito.ends_with("## 2026-08-18 — entrada nueva\n\nentrada nueva\n"));
    assert!(
        escrito.contains("entrada vieja\n\n## 2026-08-18"),
        "separa con línea en blanco: {escrito:?}"
    );
}

#[test]
fn append_a_canon_se_rechaza_por_defecto() {
    // La defensa principal (§7.1): 52 ocurrencias del anti-patrón Delta-append
    // al canon en la historia real de la KB.
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "projects/canon.md",
        "---\npermalink: kb-test/projects/canon\ntier: stable\n---\ncuerpo\n",
    );

    let err = escribe_append(
        kb.path(),
        "projects/canon.md",
        "## Delta 2026-08-18\n\nalgo\n",
        false,
    )
    .unwrap_err();

    let rechazo = err.downcast_ref::<Rechazo>().expect("debe ser gate");
    assert!(matches!(rechazo, Rechazo::AppendACanon { .. }));

    let intacto = std::fs::read_to_string(kb.path().join("projects/canon.md")).unwrap();
    assert!(!intacto.contains("Delta"), "no escribió nada");
}

#[test]
fn append_a_canon_forzado_escribe_y_queda_registrado() {
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "projects/canon.md",
        "---\npermalink: kb-test/projects/canon\ntier: core\n---\ncuerpo\n",
    );

    let esc = escribe_append(kb.path(), "projects/canon.md", "excepcion\n", true).unwrap();

    assert!(esc.forzado, "el escape queda auditable en el envelope");
    let escrito = std::fs::read_to_string(kb.path().join("projects/canon.md")).unwrap();
    assert!(escrito.contains("excepcion"));
}

const NOTA_LOG: &str = "---\npermalink: kb-test/log/b\ntier: log\n---\n## 2026-10-16 — foo\n- a\n";

fn cabeceras_de(err: &anyhow::Error) -> Vec<String> {
    match err.downcast_ref::<Rechazo>().expect("debe ser gate") {
        Rechazo::CabeceraDuplicada { cabeceras } => cabeceras.clone(),
        otro => panic!("rechazo inesperado: {otro:?}"),
    }
}

#[test]
fn append_rechaza_cabecera_que_ya_existe() {
    let kb = kb_falsa();
    let ruta = escribe_nota(&kb, "log/b.md", NOTA_LOG);

    // Bloque con dos cabeceras, una sola duplicada; la repetida dentro del
    // propio bloque no cuenta como colisión.
    let err = escribe_append(
        kb.path(),
        "log/b.md",
        "## 2026-10-16 — foo\n- x\n## 2026-10-16 — nueva\n- y\n## 2026-10-16 — nueva\n",
        false,
    )
    .unwrap_err();

    assert_eq!(cabeceras_de(&err), vec!["## 2026-10-16 — foo".to_string()]);
    assert_eq!(std::fs::read_to_string(ruta).unwrap(), NOTA_LOG);
}

#[test]
fn append_con_force_admite_cabecera_duplicada() {
    let kb = kb_falsa();
    let ruta = escribe_nota(&kb, "log/b.md", NOTA_LOG);

    let esc = escribe_append(kb.path(), "log/b.md", "## 2026-10-16 — foo\n- x\n", true).unwrap();

    assert!(esc.forzado);
    assert!(std::fs::read_to_string(ruta).unwrap().contains("- x"));
}

#[test]
fn append_con_cabecera_nueva_anexa() {
    let kb = kb_falsa();
    let ruta = escribe_nota(&kb, "log/b.md", NOTA_LOG);

    escribe_append(kb.path(), "log/b.md", "## 2026-10-16 — bar\n- x\n", false).unwrap();

    assert!(
        std::fs::read_to_string(ruta)
            .unwrap()
            .contains("## 2026-10-16 — bar")
    );
}

#[test]
fn append_a_canon_sigue_rechazando_por_tier_primero() {
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "projects/canon.md",
        "---\npermalink: kb-test/projects/canon\ntier: stable\n---\n## 2026-10-16 — foo\n",
    );

    let err = escribe_append(
        kb.path(),
        "projects/canon.md",
        "## 2026-10-16 — foo\n",
        false,
    )
    .unwrap_err();

    assert!(matches!(
        err.downcast_ref::<Rechazo>(),
        Some(Rechazo::AppendACanon { .. })
    ));
}

#[test]
fn append_compara_cabecera_sin_espacio_final_ni_cr() {
    let kb = kb_falsa();
    escribe_nota(
        &kb,
        "log/b.md",
        "---\npermalink: kb-test/log/b\ntier: log\n---\n## 2026-10-16 — foo \r\n- a\n",
    );

    let err =
        escribe_append(kb.path(), "log/b.md", "## 2026-10-16 — foo\n- x\n", false).unwrap_err();

    assert_eq!(cabeceras_de(&err), vec!["## 2026-10-16 — foo".to_string()]);
}

#[test]
fn append_a_nota_inexistente_falla_salvo_con_crea() {
    let kb = kb_falsa();
    assert!(escribe_append(kb.path(), "log/nueva-bitacora.md", "x\n", false).is_err());
}

// ------------------------------------------------------------ dup-gate

#[test]
fn dup_gate_caza_el_unico_duplicado_real_de_la_historia() {
    // 2026-07-11: se creó `log/ai-news-bitacora.md` existiendo ya la canónica
    // `ai-news-pipeline-bitacora`. Único duplicado en 153 invocaciones.
    let indexados = vec![
        "kb-test/log/ai-news-pipeline-bitacora".to_string(),
        "kb-test/log/exo-bitacora".to_string(),
        "kb-test/projects/cge".to_string(),
    ];
    let candidatas = exo::escritor::dup_candidatas("ai-news-bitacora", &indexados);
    assert_eq!(candidatas.len(), 1, "debe cazar exactamente la canónica");
    assert_eq!(candidatas[0].0, "kb-test/log/ai-news-pipeline-bitacora");
}

#[test]
fn dup_gate_no_dispara_con_bitacoras_de_frentes_distintos() {
    // El falso positivo mata al guard: bitácoras y notas que comparten UNA
    // palabra son la norma en esta KB, no una señal de duplicado.
    let indexados = vec![
        "kb-test/log/exo-bitacora".to_string(),
        "kb-test/log/kbx-bitacora".to_string(),
        "kb-test/log/backlog-diario".to_string(),
        "kb-test/Backlog — frentes abiertos".to_string(),
    ];
    for nuevo in [
        "cge-bitacora",
        "backlog-frentes-abiertos",
        "zumaia-pruebas-de-ambito-v2",
    ] {
        assert!(
            exo::escritor::dup_candidatas(nuevo, &indexados).is_empty(),
            "falso positivo con {nuevo}"
        );
    }
}

#[test]
fn solape_es_simetrico_y_acotado() {
    use exo::escritor::solape_slug;
    assert_eq!(solape_slug("a-b", "b-a"), 1.0);
    assert_eq!(solape_slug("a-b", "a-b"), 1.0);
    assert_eq!(solape_slug("a", "b"), 0.0);
    assert_eq!(solape_slug("", "a"), 0.0);
    assert_eq!(solape_slug("a-b-c", "c-b-a"), solape_slug("c-b-a", "a-b-c"));
}

// -------------------------------------------- hallazgos altos del gate M4

#[test]
fn titulo_con_barra_no_crea_subdirectorio() {
    // Caso REAL de la KB: el título lleva `/` y basic-memory lo colapsa a `-`
    // en el nombre de fichero, conservando el title literal en el frontmatter.
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "pguerrero.me — Hub personal / portfolio",
        cuerpo: "cuerpo\n",
        tier: None,
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    assert_eq!(
        esc.ruta_rel, "projects/pguerrero.me — Hub personal - portfolio.md",
        "la barra colapsa a guion, como hace bm en producción"
    );
    assert!(
        kb.path().join(&esc.ruta_rel).is_file(),
        "debe ser un fichero, nunca un subdirectorio accidental"
    );
    let escrito = std::fs::read_to_string(kb.path().join(&esc.ruta_rel)).unwrap();
    assert!(
        escrito.contains("title: 'pguerrero.me — Hub personal / portfolio'\n"),
        "el title del frontmatter conserva la barra literal"
    );
}

#[test]
fn jamas_se_escribe_fuera_de_la_kb() {
    let kb = kb_falsa();
    for (dir, titulo) in [
        ("../fuera", "nota"),
        ("projects", "../../etc/passwd"),
        ("/etc", "nota"),
        ("projects/../..", "nota"),
    ] {
        let err = escribe_nueva(&NuevaNota {
            kb: kb.path(),
            proyecto: "kb-test",
            dir,
            titulo,
            cuerpo: "cuerpo\n",
            tier: None,
            dup_candidatas: &[],
            forzado: true, // ni siquiera --force lo permite: no es un gate, es error
        })
        .unwrap_err();
        assert!(
            !err.is::<Rechazo>(),
            "traversal es error duro, no gate saltable: {dir}/{titulo}"
        );
    }
    assert!(!kb.path().parent().unwrap().join("fuera").exists());
}

#[test]
fn new_forzado_queda_registrado_en_el_envelope() {
    // §7.3: una vía de excepción sin rastro es peor que no tenerla.
    let kb = kb_falsa();
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Forzada",
        cuerpo: "cuerpo\n",
        tier: None,
        dup_candidatas: &[],
        forzado: true,
    })
    .unwrap();
    assert!(esc.forzado, "--force debe ser auditable en el envelope");
}

#[test]
fn el_absolute_path_de_write_no_lleva_barra_invertida() {
    let dir = tempfile::tempdir().unwrap();
    let kb = dir.path();
    std::fs::create_dir_all(kb.join("log")).unwrap();

    // `tier: log`, no `stable`: `escribe_append` sin `--force` rechaza el
    // append a cualquier tier que no sea `log` (gate `AppendACanon`, §7.1 de
    // escritor.rs) y este test no quiere ejercer ese gate, solo la forma de
    // las rutas emitidas.
    let e = exo::escritor::escribe_nueva(&exo::escritor::NuevaNota {
        kb,
        proyecto: "kb",
        dir: "log",
        titulo: "alpha",
        cuerpo: "cuerpo\n",
        tier: Some("log"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    assert!(!e.ruta_abs.contains('\\'), "absolute_path: {}", e.ruta_abs);
    assert!(!e.ruta_rel.contains('\\'), "relative_path: {}", e.ruta_rel);

    // `write append` llega a `ruta_abs` por otro camino (la ruta relativa sale
    // del índice, no se compone), así que se ejerce aparte.
    let a = exo::escritor::escribe_append(kb, "log/alpha.md", "\nmás cuerpo\n", false).unwrap();
    assert!(!a.ruta_abs.contains('\\'), "absolute_path: {}", a.ruta_abs);
    assert!(!a.ruta_rel.contains('\\'), "relative_path: {}", a.ruta_rel);
}

// ------------------------------------------------- gate de formato (#135)

const LOG_VACIO: &str = "---\npermalink: kb-test/log/b\ntier: log\n---\n";

fn rechazo_de(err: &anyhow::Error) -> &Rechazo {
    err.downcast_ref::<Rechazo>().expect("debe ser gate")
}

#[test]
fn append_de_mas_de_15_lineas_se_rechaza_sin_escribir() {
    let kb = kb_falsa();
    let ruta = escribe_nota(&kb, "log/b.md", LOG_VACIO);
    // Cabecera + 15 hechos = 16 líneas no vacías.
    let cuerpo = format!("## 2026-10-20 — tema\n{}", "- hecho\n".repeat(15));

    let err = escribe_append(kb.path(), "log/b.md", &cuerpo, false).unwrap_err();

    assert!(matches!(
        rechazo_de(&err),
        Rechazo::CuerpoLargo { lineas: 16 }
    ));
    assert_eq!(std::fs::read_to_string(ruta).unwrap(), LOG_VACIO);
}

#[test]
fn append_de_exactamente_15_lineas_pasa() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);
    let cuerpo = format!("## 2026-10-20 — tema\n{}", "- hecho\n".repeat(14));

    escribe_append(kb.path(), "log/b.md", &cuerpo, false).unwrap();
}

#[test]
fn append_con_cabecera_fuera_de_formato_se_rechaza() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);

    for mala in [
        "## Delta 2026-08-18",
        "## 2026-10-20 - guion corto",
        "## 2026-10-20 — ",
        "## 26-10-20 — tema",
    ] {
        let err =
            escribe_append(kb.path(), "log/b.md", &format!("{mala}\n- x\n"), false).unwrap_err();
        match rechazo_de(&err) {
            Rechazo::CabeceraInvalida {
                cabeceras,
                generica,
            } => {
                assert_eq!(cabeceras, &vec![mala.trim_end().to_string()]);
                assert!(!generica, "{mala}: es de formato, no genérica");
            }
            otro => panic!("{mala}: rechazo inesperado {otro:?}"),
        }
    }
}

#[test]
fn append_con_etiqueta_generica_se_rechaza() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);

    for g in [
        "canon",
        "Delta",
        "detalle",
        "distill",
        "Sesión",
        "movido del canon",
    ] {
        let cab = format!("## 2026-10-20 — {g}");
        let err =
            escribe_append(kb.path(), "log/b.md", &format!("{cab}\n- x\n"), false).unwrap_err();
        assert!(
            matches!(
                rechazo_de(&err),
                Rechazo::CabeceraInvalida { generica: true, .. }
            ),
            "{g}: {err}"
        );
    }
}

#[test]
fn append_acepta_etiqueta_con_tema_detras() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);

    escribe_append(
        kb.path(),
        "log/b.md",
        "## 2026-10-20 — delta del gate de append\n- x\n",
        false,
    )
    .unwrap();
}

#[test]
fn append_force_salta_el_gate_de_formato_y_queda_forzado() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);
    let cuerpo = format!("## Delta\n{}", "- hecho\n".repeat(20));

    let esc = escribe_append(kb.path(), "log/b.md", &cuerpo, true).unwrap();

    assert!(esc.forzado);
}

#[test]
fn append_de_bloques_movidos_no_tiene_tope_de_lineas() {
    // distill y auto-distill vuelcan el sidecar `-moved.md`: bloques
    // verbatim del canon, con su cabecera `movido del canon: <tema>`.
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);
    let cuerpo = format!(
        "## 2026-10-20 — movido del canon: uno\n{}## 2026-10-20 — movido del canon: dos\n{}",
        "- hecho\n".repeat(30),
        "- hecho\n".repeat(30),
    );

    escribe_append(kb.path(), "log/b.md", &cuerpo, false).unwrap();
}

#[test]
fn append_mixto_con_una_cabecera_no_movida_sigue_con_tope() {
    let kb = kb_falsa();
    escribe_nota(&kb, "log/b.md", LOG_VACIO);
    let cuerpo = format!(
        "## 2026-10-20 — movido del canon: uno\n- x\n## 2026-10-20 — normal\n{}",
        "- hecho\n".repeat(30),
    );

    let err = escribe_append(kb.path(), "log/b.md", &cuerpo, false).unwrap_err();

    assert!(matches!(rechazo_de(&err), Rechazo::CuerpoLargo { .. }));
}

// ------------------------------------------------- frontmatter válido (#181)

#[test]
fn nueva_con_titulo_de_caracteres_yaml_conflictivos_parsea_y_se_indexa() {
    let kb = kb_falsa();
    let titulo = "frentes: app Android # UI 'con IA'";
    let esc = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo,
        cuerpo: "cuerpo\n",
        tier: Some("stable"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap();

    // El nombre de fichero tiene que valer en Windows (la KB se sincroniza por
    // git entre plataformas); el `title` del frontmatter queda intacto.
    assert_eq!(
        esc.ruta_rel,
        "projects/frentes- app Android # UI 'con IA'.md"
    );

    let nota = exo::nota::parsea_nota(&kb.path().join(&esc.ruta_rel))
        .unwrap()
        .expect("el indexer debe ver el permalink");
    assert_eq!(nota.titulo, titulo);
    assert_eq!(nota.permalink, esc.permalink);
    assert_eq!(nota.tier.as_deref(), Some("stable"));
}

#[test]
fn nueva_con_from_de_frontmatter_roto_falla_y_no_deja_fichero() {
    let kb = kb_falsa();
    let err = escribe_nueva(&NuevaNota {
        kb: kb.path(),
        proyecto: "kb-test",
        dir: "projects",
        titulo: "Rota",
        cuerpo: "---\ntags: [a, b\nroto: : :\n---\ncuerpo\n",
        tier: Some("stable"),
        dup_candidatas: &[],
        forzado: false,
    })
    .unwrap_err();

    assert!(err.to_string().contains("YAML inválido"), "{err}");
    let ficheros = std::fs::read_dir(kb.path().join("projects"))
        .unwrap()
        .count();
    assert_eq!(ficheros, 0, "no debe quedar ni la nota ni un temporal");
}

// ------------------------------------------------------- gate de secretos

// Fixtures por concatenación: ningún literal completo con forma de secreto.
fn token_gh() -> String {
    format!("gh{}_{}", "p", "aB3dE5".repeat(6))
}

fn pem(lineas_cuerpo: usize) -> String {
    let mut s = format!("-----BEGIN {} KEY-----\n", "PRIVATE");
    for _ in 0..lineas_cuerpo {
        s.push_str("QUJDREVGR0hJSktMTU5PUFFSU1RVVldY\n");
    }
    s.push_str(&format!("-----END {} KEY-----\n", "PRIVATE"));
    s
}

const BITACORA: &str =
    "---\npermalink: kb-test/log/x-bitacora\ntier: log\n---\n# X\n\nentrada vieja\n";

fn kb_con_bitacora() -> (tempfile::TempDir, std::path::PathBuf) {
    let kb = kb_falsa();
    let ruta = escribe_nota(&kb, "log/x-bitacora.md", BITACORA);
    (kb, ruta)
}

fn es_secreto(e: &anyhow::Error) -> bool {
    matches!(e.downcast_ref::<Rechazo>(), Some(Rechazo::Secreto { .. }))
}

fn nueva<'a>(
    kb: &'a std::path::Path,
    titulo: &'a str,
    cuerpo: &'a str,
    forzado: bool,
) -> NuevaNota<'a> {
    NuevaNota {
        kb,
        proyecto: "kb-test",
        dir: "projects",
        titulo,
        cuerpo,
        tier: Some("stable"),
        dup_candidatas: &[],
        forzado,
    }
}

#[test]
fn append_con_token_se_rechaza_sin_escribir() {
    let (kb, ruta) = kb_con_bitacora();
    let texto = format!("## 2026-12-16 — prueba\n{}\n", token_gh());
    let e = escribe_append(kb.path(), "log/x-bitacora.md", &texto, false).unwrap_err();
    assert!(es_secreto(&e), "{e}");
    assert_eq!(std::fs::read_to_string(ruta).unwrap(), BITACORA);
}

#[test]
fn append_con_token_y_force_se_rechaza() {
    let (kb, ruta) = kb_con_bitacora();
    let texto = format!("## 2026-12-16 — prueba\n{}\n", token_gh());
    let e = escribe_append(kb.path(), "log/x-bitacora.md", &texto, true).unwrap_err();
    assert!(es_secreto(&e), "{e}");
    assert_eq!(std::fs::read_to_string(ruta).unwrap(), BITACORA);
}

#[test]
fn nueva_con_pem_se_rechaza_sin_crear() {
    for forzado in [false, true] {
        let kb = kb_falsa();
        let cuerpo = pem(2);
        let e = escribe_nueva(&nueva(kb.path(), "Con clave", &cuerpo, forzado)).unwrap_err();
        assert!(es_secreto(&e), "forzado={forzado}: {e}");
        assert!(!kb.path().join("projects/Con clave.md").exists());
    }
}

#[test]
fn nueva_con_token_en_el_titulo_se_rechaza() {
    let kb = kb_falsa();
    let titulo = format!("AK{}{}", "IA", "ABCDEFGH12345678");
    let e = escribe_nueva(&nueva(kb.path(), &titulo, "cuerpo limpio\n", false)).unwrap_err();
    assert!(es_secreto(&e), "{e}");
    let hay_ficheros = std::fs::read_dir(kb.path().join("projects"))
        .unwrap()
        .count();
    assert_eq!(hay_ficheros, 0);
}

#[test]
fn append_con_pem_largo_sale_como_secreto() {
    let (kb, _) = kb_con_bitacora();
    let texto = format!("## 2026-12-16 — prueba\n{}", pem(20));
    let e = escribe_append(kb.path(), "log/x-bitacora.md", &texto, false).unwrap_err();
    assert!(es_secreto(&e), "debía ser Secreto, no CuerpoLargo: {e}");
}

#[test]
fn append_con_marca_pasa() {
    let (kb, ruta) = kb_con_bitacora();
    let texto = format!(
        "## 2026-12-16 — prueba\n{} {}\n",
        token_gh(),
        exo::secretos::MARCA_PERMITE
    );
    escribe_append(kb.path(), "log/x-bitacora.md", &texto, false).unwrap();
    assert!(std::fs::read_to_string(ruta).unwrap().ends_with(&texto));
}

#[test]
fn append_con_solo_nivel_b_pasa() {
    let (kb, ruta) = kb_con_bitacora();
    let texto = format!(
        "## 2026-12-16 — prueba\npassword={}\n",
        "a1b2c3d4e5f6g7h8i9j0"
    );
    escribe_append(kb.path(), "log/x-bitacora.md", &texto, false).unwrap();
    assert!(std::fs::read_to_string(ruta).unwrap().ends_with(&texto));
}
