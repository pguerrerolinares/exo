//! Captura automática de punta a punta por el hook real: payloads completos de Claude Code
//! entran por stdin de `exo hook claude <Evento>`; HOME, estado, KB y config son del tempdir.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Entorno {
    dir: tempfile::TempDir,
    kb: PathBuf,
    repo: PathBuf,
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}");
}

impl Entorno {
    fn nuevo() -> Entorno {
        let dir = tempfile::tempdir().unwrap();
        let (kb, repo) = (dir.path().join("kb"), dir.path().join("repo"));
        for r in [&kb, &repo] {
            std::fs::create_dir_all(r).unwrap();
            git(r, &["init", "-q"]);
            git(r, &["config", "user.email", "ana@example.com"]);
            git(r, &["config", "user.name", "Ana"]);
            git(r, &["commit", "-q", "--allow-empty", "-m", "inicio"]);
        }
        Entorno { dir, kb, repo }
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn comando(&self, evento: &str, ociosa_s: &str) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_exo"));
        c.args(["hook", "claude", evento])
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path())
            .env("EXO_STATE_DIR", self.state())
            .env("EXO_KB", &self.kb)
            .env("EXO_KB_NAME", "kbprueba")
            .env("EXO_BIN", env!("CARGO_BIN_EXE_exo"))
            .env("EXO_CONFIG", self.dir.path().join("sin-config.toml"))
            .env("EXO_CAPTURA_OCIOSA_S", ociosa_s)
            .env_remove("EXO_CAPTURA")
            .env_remove("EXO_HOOK_PANIC")
            .env_remove("EXO_INDEX")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }

    fn corre(&self, mut c: Command, payload: &Value) -> (Output, Duration) {
        use std::io::Write;
        let t = Instant::now();
        let mut h = c.spawn().unwrap();
        h.stdin
            .take()
            .unwrap()
            .write_all(payload.to_string().as_bytes())
            .unwrap();
        let o = h.wait_with_output().unwrap();
        (o, t.elapsed())
    }

    fn hook(&self, evento: &str, payload: &Value) -> Output {
        self.hook_ociosa(evento, "1800", payload)
    }

    fn hook_ociosa(&self, evento: &str, ociosa_s: &str, payload: &Value) -> Output {
        let o = self.corre(self.comando(evento, ociosa_s), payload).0;
        assert!(o.status.success(), "{evento}: {o:?}");
        o
    }

    fn base(&self, sid: &str, evento: &str) -> Value {
        json!({
            "session_id": sid,
            "transcript_path": format!("/home/u/.claude/projects/p/{sid}.jsonl"),
            "cwd": self.repo,
            "hook_event_name": evento,
        })
    }

    fn post(&self, evento: &str, sid: &str, tool: &str, input: Value) -> Value {
        let mut p = self.base(sid, evento);
        p["tool_name"] = json!(tool);
        p["tool_input"] = input;
        p["tool_use_id"] = json!("toolu_01");
        if evento == "PostToolUse" {
            p["tool_response"] = json!({"success": true});
        } else {
            p["error"] = json!("fallo");
        }
        p
    }

    fn edita(&self, sid: &str, ruta: &Path) {
        let p = self.post(
            "PostToolUse",
            sid,
            "Edit",
            json!({"file_path": ruta, "old_string": "a", "new_string": "b"}),
        );
        self.hook("PostToolUse", &p);
    }

    fn stop(&self, sid: &str, mensaje: &str, ociosa_s: &str) {
        let mut p = self.base(sid, "Stop");
        p["last_assistant_message"] = json!(mensaje);
        p["stop_hook_active"] = json!(false);
        self.hook_ociosa("Stop", ociosa_s, &p);
    }

    fn pendiente(&self, sid: &str) -> PathBuf {
        self.state()
            .join(format!("captura/pendientes/claude-{sid}.json"))
    }

    fn journal(&self, sid: &str) -> Vec<Value> {
        let r = self.state().join(format!("sessions/claude-{sid}.jsonl"));
        std::fs::read_to_string(r)
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn marca_kb(&self, sid: &str) -> bool {
        self.journal(sid)
            .iter()
            .any(|r| r["kind"] == "mark" && r["code"] == "kb-escrita")
    }

    fn centinela(&self, sid: &str, code: &str) -> bool {
        self.state()
            .join(format!("sessions/claude-{sid}.jsonl.{code}.ok"))
            .exists()
    }

    /// Espera (≤10 s) a que el barrendero desacoplado deje `texto` en la bandeja de la KB.
    fn espera_bandeja(&self, texto: &str) -> String {
        let fin = Instant::now() + Duration::from_secs(10);
        loop {
            let b =
                std::fs::read_to_string(self.kb.join("log/sesiones-ana.md")).unwrap_or_default();
            if b.contains(texto) || Instant::now() > fin {
                return b;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[test]
fn stop_crea_el_borrador_con_el_mensaje() {
    let e = Entorno::nuevo();
    e.edita("s1", &e.repo.join("a.txt"));
    e.stop("s1", "Dejé el parser listo", "1800");
    let b: Value = serde_json::from_slice(&std::fs::read(e.pendiente("s1")).unwrap()).unwrap();
    assert_eq!(b["ultimo_mensaje"], "Dejé el parser listo");
    assert_eq!(b["cerrada"], false);
}

#[test]
fn stop_de_un_subagente_no_deja_borrador() {
    let e = Entorno::nuevo();
    let mut p = e.base("s1", "Stop");
    p["agent_id"] = json!("ag1");
    p["last_assistant_message"] = json!("x");
    e.hook("Stop", &p);
    assert!(!e.pendiente("s1").exists());
}

// Un cierre limpio no espera a la ociosidad (1800 s aquí): SessionEnd cierra el borrador y el
// barrendero desacoplado lo deja en la bandeja. Si esto cae, mira `soporte(CapturaCierre, Claude)`
// y el bloque `SessionEnd` de hooks.json antes que el barrendero.
#[test]
fn session_end_cierra_y_la_entrada_llega_a_la_bitacora_sin_esperar_al_hijo() {
    let e = Entorno::nuevo();
    e.edita("s1", &e.repo.join("a.txt"));
    e.stop("s1", "Cerré el hueco del parser", "1800");
    let mut p = e.base("s1", "SessionEnd");
    p["reason"] = json!("prompt_input_exit");
    let (o, dur) = e.corre(e.comando("SessionEnd", "1800"), &p);
    assert!(o.status.success());
    assert!(o.stdout.is_empty(), "{o:?}");
    assert!(dur < Duration::from_millis(500), "SessionEnd tardó {dur:?}");
    let b: Value = serde_json::from_slice(&std::fs::read(e.pendiente("s1")).unwrap_or_default())
        .unwrap_or(Value::Null);
    // El barrendero puede haber retirado ya el borrador; si sigue, está cerrado.
    assert!(b.is_null() || b["cerrada"] == true, "{b}");
    let bandeja = e.espera_bandeja("Cerré el hueco del parser");
    assert!(bandeja.contains("Cerré el hueco del parser"), "{bandeja}");
}

#[test]
fn session_start_de_otra_sesion_promueve_el_borrador_huerfano() {
    let e = Entorno::nuevo();
    e.edita("vieja", &e.repo.join("a.txt"));
    e.stop("vieja", "Quedó a medias la migración", "1800");
    assert!(e.pendiente("vieja").exists());

    let mut p = e.base("nueva", "SessionStart");
    p["source"] = json!("startup");
    e.hook_ociosa("SessionStart", "0", &p);

    let bandeja = e.espera_bandeja("Quedó a medias la migración");
    assert!(bandeja.contains("Quedó a medias la migración"), "{bandeja}");
    assert!(e.centinela("nueva", "captura"));
}

#[test]
fn el_centinela_se_escribe_aunque_el_state_dir_sea_nuevo() {
    let e = Entorno::nuevo();
    assert!(!e.state().join("sessions").exists());
    let mut p = e.base("primera", "SessionStart");
    p["source"] = json!("startup");
    e.hook_ociosa("SessionStart", "1800", &p);
    assert!(e.centinela("primera", "captura"));
}

#[test]
fn edit_en_la_kb_y_exo_write_dejan_mark_y_centinela_pero_no_asi_un_fallo() {
    let e = Entorno::nuevo();

    e.hook(
        "PostToolUse",
        &e.post(
            "PostToolUse",
            "ed",
            "Edit",
            json!({"file_path": e.kb.join("log/x.md")}),
        ),
    );
    assert!(e.marca_kb("ed"));
    assert!(e.centinela("ed", "kb-escrita"));

    // Más de 200 B antes del `exo write`: el journal trunca, el hook ve el comando completo.
    let largo = format!(
        "echo {} && exo write append --path log/x.md",
        "x".repeat(300)
    );
    e.hook(
        "PostToolUse",
        &e.post("PostToolUse", "sh", "Bash", json!({"command": largo})),
    );
    assert!(e.marca_kb("sh"));
    assert!(e.centinela("sh", "kb-escrita"));

    e.hook(
        "PostToolUse",
        &e.post(
            "PostToolUse",
            "fuera",
            "Edit",
            json!({"file_path": e.repo.join("a.txt")}),
        ),
    );
    e.hook(
        "PostToolUse",
        &e.post(
            "PostToolUse",
            "fuera",
            "Bash",
            json!({"command": "exo search write"}),
        ),
    );
    assert!(!e.marca_kb("fuera"));

    e.hook(
        "PostToolUseFailure",
        &e.post(
            "PostToolUseFailure",
            "fallo",
            "Edit",
            json!({"file_path": e.kb.join("log/x.md")}),
        ),
    );
    assert!(!e.marca_kb("fallo"));
    assert!(!e.centinela("fallo", "kb-escrita"));
}

#[test]
fn con_panic_en_captura_el_hook_sale_0_y_en_silencio() {
    let e = Entorno::nuevo();
    let mut p = e.base("s1", "Stop");
    p["last_assistant_message"] = json!("x");
    let mut c = e.comando("Stop", "1800");
    c.env("EXO_HOOK_PANIC", "captura");
    let (o, _) = e.corre(c, &p);
    assert!(o.status.success());
    assert!(o.stdout.is_empty(), "{o:?}");
    assert!(!e.pendiente("s1").exists());
}

#[test]
fn cada_escritura_en_la_kb_deja_su_marca_para_que_cada_tramo_la_vea() {
    let e = Entorno::nuevo();
    for _ in 0..2 {
        e.hook(
            "PostToolUse",
            &e.post(
                "PostToolUse",
                "dos",
                "Edit",
                json!({"file_path": e.kb.join("log/x.md")}),
            ),
        );
    }
    let marcas = e
        .journal("dos")
        .iter()
        .filter(|r| r["kind"] == "mark" && r["code"] == "kb-escrita")
        .count();
    assert_eq!(marcas, 2);
    assert!(e.centinela("dos", "kb-escrita"));
}

/// Retocar una nota que no es bitácora (una regla dura, un canon) no documenta la sesión: con
/// la marca puesta, la sesión que construyó los guards de exo#332 se quedó sin apunte.
#[test]
fn un_retoque_del_canon_no_anula_el_apunte_de_la_sesion() {
    let e = Entorno::nuevo();
    e.edita("ret", &e.repo.join("src/guard.rs"));
    e.edita("ret", &e.kb.join("core/reglas-duras.md"));
    assert!(!e.marca_kb("ret"));
    assert!(!e.centinela("ret", "kb-escrita"));

    e.stop("ret", "Guards mergeados.", "1800");
    e.hook("SessionEnd", &e.base("ret", "SessionEnd"));

    let b = e.espera_bandeja("Guards mergeados.");
    assert!(b.contains("src/guard.rs"), "{b}");
}
