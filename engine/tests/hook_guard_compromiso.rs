use exo::config::Uso;
use exo::hook::evento::{Decision, Entorno, Evento, EventoKind, Harness};
use exo::hook::guards::compromiso::{TEXTO, compromiso};
use exo::hook::reflex::lee_cola;

fn entorno(dir: &std::path::Path, compromiso: bool) -> Entorno {
    let mut seams = exo::state::Seams::resuelve(|_| None);
    seams.uso = Some(Uso {
        mapa: false,
        compromiso,
        bloqueo: false,
        mapa_cap: None,
    });
    Entorno {
        state_dir: dir.to_path_buf(),
        reflex_log: dir.join("reflex.jsonl"),
        rutas: exo::state::Rutas::resuelve(std::path::Path::new("."), |_| None),
        seams,
        cdpath_definido: false,
        panic_guard: None,
    }
}

fn ups(prompt: &str) -> Evento {
    Evento {
        harness: Harness::Claude,
        kind: EventoKind::UserPromptSubmit,
        session_id: "s".into(),
        cwd: "/x".into(),
        agent_id: String::new(),
        agent_type: String::new(),
        source: String::new(),
        prompt: prompt.into(),
        crudo: String::new(),
        tool: None,
    }
}

fn log(en: &Entorno) -> Vec<(String, String)> {
    lee_cola(en, 50)
        .iter()
        .map(|v| {
            (
                v["reflex"].as_str().unwrap().into(),
                v["payload"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[test]
fn el_texto_cabe_en_300_bytes() {
    assert!(TEXTO.len() <= 300, "{}", TEXTO.len());
    assert!(TEXTO.contains("KB: <ruta del mapa>") && TEXTO.contains("KB: no"));
}

#[test]
fn inyecta_con_compromiso_activo() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path(), true);
    assert_eq!(
        compromiso(&ups("arregla el bug de login"), &en),
        Decision::Steer(TEXTO.into())
    );
    assert_eq!(log(&en), vec![("kb-compromiso".into(), String::new())]);
}

#[test]
fn omite_prompts_que_no_son_del_usuario() {
    let casos = [
        ("", "vacio"),
        ("  \n", "vacio"),
        ("/exo:plan algo", "slash"),
        ("  /clear", "slash"),
        ("<task-notification>x</task-notification>", "no-usuario"),
        ("<agent-message from=\"a\">hola", "no-usuario"),
        ("<side-sessions-event>x", "no-usuario"),
    ];
    for (prompt, motivo) in casos {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(d.path(), true);
        assert_eq!(compromiso(&ups(prompt), &en), Decision::Allow, "{prompt:?}");
        assert_eq!(
            log(&en),
            vec![("kb-compromiso".into(), format!("omitido={motivo}"))],
            "{prompt:?}"
        );
    }
}

#[test]
fn una_etiqueta_en_medio_del_prompt_no_lo_omite() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path(), true);
    let p = "explica qué es <task-notification> en el harness";
    assert_eq!(compromiso(&ups(p), &en), Decision::Steer(TEXTO.into()));
}

#[test]
fn apagado_no_inyecta_ni_registra() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path(), false);
    assert_eq!(compromiso(&ups("hola"), &en), Decision::Allow);
    assert!(log(&en).is_empty());
}
