//! Las claves de los fixtures se arman por partes: ningún literal del repo casa con
//! `secretos::escanea`, y el propio guard no bloquea al editar este fichero.

use exo::hook::evento::{Clase, Decision, Entorno, Evento, EventoKind, Harness, Tool, clasifica};
use exo::hook::guards::secretos::secretos;
use exo::hook::reflex::lee_cola;
use serde_json::{Value, json};

fn entorno(d: &tempfile::TempDir) -> Entorno {
    Entorno {
        state_dir: d.path().to_path_buf(),
        reflex_log: d.path().join("log.jsonl"),
        rutas: exo::state::Rutas::resuelve(std::path::Path::new("."), |_| None),
        seams: exo::state::Seams::resuelve(|_| None),
        cdpath_definido: false,
        panic_guard: None,
    }
}

fn ev(h: Harness, nombre: &str, input: Value) -> Evento {
    let (clase, command, paths) = match h {
        Harness::Claude => clasifica(nombre, &input),
        Harness::Codex => exo::hook::codex::clasifica(nombre, &input),
    };
    Evento {
        harness: h,
        kind: EventoKind::PreToolUse,
        session_id: "s".into(),
        cwd: "/tmp/x".into(),
        agent_id: String::new(),
        agent_type: String::new(),
        source: String::new(),
        prompt: String::new(),
        crudo: json!({"tool_name": nombre, "tool_input": input}).to_string(),
        tool: Some(Tool {
            nombre: nombre.into(),
            clase,
            input,
            command,
            paths,
        }),
    }
}

fn gh() -> String {
    format!("{}_{}", "ghp", "Ab1".repeat(12))
}
fn aws() -> String {
    format!("{}{}", "AKIA", "QWERTYUIOP234567")
}
fn ant() -> String {
    format!("{}-ant-api03-{}", "sk", "Xy9_".repeat(10))
}

fn decide(e: &Evento) -> (Decision, Vec<Value>) {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(&d);
    let r = secretos(e, &en);
    (r, lee_cola(&en, 10))
}

fn es_deny(d: &Decision) -> bool {
    matches!(d, Decision::Deny(r) if r.contains("read -rs") && r.contains("exo:allow-secret"))
}

#[test]
fn deny_de_un_secreto_nivel_a_en_cada_tool() {
    let casos = [
        ev(
            Harness::Claude,
            "Bash",
            json!({"command": format!("export GH={}", gh())}),
        ),
        ev(
            Harness::Claude,
            "PowerShell",
            json!({"command": format!("$env:GH='{}'", gh())}),
        ),
        ev(
            Harness::Claude,
            "Write",
            json!({"file_path": "/r/.env", "content": format!("A=1\nAWS={}\n", aws())}),
        ),
        ev(
            Harness::Claude,
            "Edit",
            json!({"file_path": "/r/c.py", "old_string": "x", "new_string": format!("k = \"{}\"", ant())}),
        ),
        ev(
            Harness::Claude,
            "NotebookEdit",
            json!({"notebook_path": "/r/n.ipynb", "new_source": format!("k = '{}'", ant())}),
        ),
        ev(
            Harness::Codex,
            "Bash",
            json!({"command": format!("curl -u x:{} u", gh())}),
        ),
        ev(
            Harness::Codex,
            "apply_patch",
            json!({"command": format!("*** Begin Patch\n*** Add File: a.env\n+K={}\n*** End Patch", aws())}),
        ),
    ];
    for e in &casos {
        let (d, log) = decide(e);
        assert!(es_deny(&d), "{}: {d:?}", e.tool.as_ref().unwrap().nombre);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0]["reflex"], "secretos-deny");
        let texto = format!("{d:?} {}", log[0]);
        for s in [gh(), aws(), ant()] {
            assert!(
                !texto.contains(&s),
                "el valor no sale ni en la razón ni en el log"
            );
        }
    }
}

#[test]
fn la_marca_en_la_linea_deja_pasar() {
    let e = ev(
        Harness::Claude,
        "Write",
        json!({"file_path": "/r/t.rs", "content": format!("let k = \"{}\"; // exo:allow-secret\n", aws())}),
    );
    let (d, log) = decide(&e);
    assert_eq!(d, Decision::Allow);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["reflex"], "secretos-permitida");
}

#[test]
fn referencias_y_formas_ambiguas_no_se_deniegan() {
    for cmd in [
        "git clone https://x-access-token:$GITHUB_TOKEN@github.com/o/r",
        "psql postgres://${DB_USER}:${DB_PASS}@db/x",
        "curl -H 'Authorization: Bearer YOUR_ANTHROPIC_API_KEY_HERE' u",
        "echo ids: 4096 1024 2048 5121",
    ] {
        let (d, _) = decide(&ev(Harness::Claude, "Bash", json!({"command": cmd})));
        assert_eq!(d, Decision::Allow, "{cmd}");
    }
}

#[test]
fn apply_patch_que_borra_un_secreto_pasa() {
    let patch = format!(
        "*** Begin Patch\n*** Update File: a.env\n@@\n-K={}\n+K=$K\n*** End Patch",
        aws()
    );
    let (d, _) = decide(&ev(
        Harness::Codex,
        "apply_patch",
        json!({"command": patch}),
    ));
    assert_eq!(d, Decision::Allow);
}

#[test]
fn edit_sin_ruta_tambien_se_escanea() {
    let (d, _) = decide(&ev(
        Harness::Claude,
        "Edit",
        json!({"old_string": "x", "new_string": gh()}),
    ));
    assert!(es_deny(&d), "{d:?}");
}

/// Con el runner entero: el secreto en un comando que también dispara otros guards
/// (estado-compartido registra el comando) no deja el valor en el reflex-log.
#[test]
fn el_reflex_log_no_guarda_el_valor_aunque_otro_guard_anote_el_comando() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(&d);
    let cmd = format!("cd /srv/r && git stash && curl -u x:{} u", gh());
    let stdin = json!({"session_id":"s","cwd":"/srv/r","hook_event_name":"PreToolUse",
        "tool_name":"Bash","tool_input":{"command": cmd}})
    .to_string();
    let out = exo::hook::runner::ejecutar(&en, "claude", "PreToolUse", None, stdin.as_bytes());
    assert!(out.contains("\"deny\""), "gana deny: {out}");
    let log = std::fs::read_to_string(&en.reflex_log).unwrap();
    assert!(log.contains("estado-compartido-ask"), "{log}");
    assert!(!log.contains(&gh()), "{log}");
    assert!(!out.contains(&gh()), "{out}");
}

/// PEM, nivel B y tarjeta tampoco quedan en claro cuando otro guard anota el comando.
#[test]
fn el_reflex_log_no_guarda_pem_ni_nivel_b_ni_tarjeta() {
    let cuerpo = format!("MIIE{}", "owIBAAKCAQEAu1SU".repeat(4));
    let pem = format!(
        "printf '%s' \"-----BEGIN RSA {} KEY-----\n{cuerpo}\n-----END RSA {} KEY-----\" > k\ngit stash",
        "PRIVATE", "PRIVATE"
    );
    let tarjeta = format!("{}{}", "41111111", "11111111");
    for (cmd, valor) in [
        (pem, cuerpo.clone()),
        (
            "mysql --password hunter2hunter2xyz9 db; git stash".to_string(),
            "hunter2hunter2xyz9".to_string(),
        ),
        (
            format!("echo {tarjeta} > c; git reset --hard"),
            tarjeta.clone(),
        ),
    ] {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(&d);
        let stdin = json!({"session_id":"s","cwd":"/srv/r","hook_event_name":"PreToolUse",
            "tool_name":"Bash","tool_input":{"command": cmd}})
        .to_string();
        exo::hook::runner::ejecutar(&en, "claude", "PreToolUse", None, stdin.as_bytes());
        let log = std::fs::read_to_string(&en.reflex_log).unwrap();
        assert!(log.contains("estado-compartido-ask"), "{log}");
        assert!(!log.contains(&valor), "{cmd}\n{log}");
    }
}

/// verify lee el comando del journal: una asignación de nivel B redacta el valor, no la línea.
#[test]
fn redacta_nivel_b_conserva_el_comando() {
    let r = exo::secretos::redacta("TOKEN_FILE=/home/u/.config/app/token.json cargo test");
    assert!(r.contains("cargo test"), "{r}");
    assert!(!r.contains("token.json"), "{r}");
}

#[test]
fn nivel_b_solo_informa() {
    let e = ev(
        Harness::Claude,
        "Bash",
        json!({"command": "mysql --password hunter2hunter2xyz9 db"}),
    );
    let (d, log) = decide(&e);
    assert_eq!(d, Decision::Allow);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["reflex"], "secretos-b");
    assert!(!log[0].to_string().contains("hunter2hunter2xyz9"));
}

#[test]
fn sin_secreto_no_actua_ni_registra() {
    for e in [
        ev(
            Harness::Claude,
            "Bash",
            json!({"command": "ls -la && git status"}),
        ),
        ev(
            Harness::Claude,
            "Write",
            json!({"file_path": "/r/a.md", "content": "hola, sk-learn\n"}),
        ),
        ev(
            Harness::Claude,
            "Edit",
            json!({"file_path": "/r/a.md", "old_string": aws(), "new_string": "x"}),
        ),
        // Agent no es Bash/Write/Edit: el prompt de un subagente no se escanea aquí.
        ev(
            Harness::Claude,
            "Agent",
            json!({"prompt": format!("usa {}", gh())}),
        ),
    ] {
        let (d, log) = decide(&e);
        assert_eq!(d, Decision::Allow, "{:?}", e.tool.as_ref().unwrap().input);
        assert!(log.is_empty());
    }
}

#[test]
fn tool_de_shell_sin_command_no_actua() {
    let mut e = ev(Harness::Claude, "Bash", json!({}));
    e.tool.as_mut().unwrap().clase = Clase::Shell;
    assert_eq!(decide(&e).0, Decision::Allow);
}
