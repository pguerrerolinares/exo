//! Reglas con disparador (`cuando:`) contra el binario real: `exo rules` las separa del bloque
//! y `exo hook … PreToolUse` las entrega de una en una. KB, repo y estado en tempfile.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const COMMIT: &str = "Los mensajes de commit acaban con «Visto: …».";
const CUANDO_COMMIT: &str = r"shell ^git\b.*\bcommit\b";

struct Mundo {
    dir: tempfile::TempDir,
}

impl Mundo {
    fn nuevo() -> Self {
        let m = Mundo {
            dir: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(m.kb().join("projects")).unwrap();
        let repo = m.repo();
        std::fs::create_dir_all(&repo).unwrap();
        let vacio = m.dir.path().join("gitconfig");
        std::fs::write(&vacio, "").unwrap();
        for args in [
            &["init", "-q"][..],
            &["commit", "-q", "--allow-empty", "-m", "i"][..],
        ] {
            let s = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .env("GIT_CONFIG_GLOBAL", &vacio)
                .env("GIT_CONFIG_SYSTEM", &vacio)
                .env("GIT_AUTHOR_NAME", "f")
                .env("GIT_AUTHOR_EMAIL", "f@k.local")
                .env("GIT_COMMITTER_NAME", "f")
                .env("GIT_COMMITTER_EMAIL", "f@k.local")
                .output()
                .unwrap();
            assert!(s.status.success(), "git {args:?}");
        }
        // `bloqueo` no gobierna este guard: se deja en su defecto.
        std::fs::write(m.dir.path().join("config.toml"), "[uso]\nmapa = false\n").unwrap();
        m
    }

    fn kb(&self) -> PathBuf {
        self.dir.path().join("kb")
    }

    fn repo(&self) -> PathBuf {
        self.dir.path().join("demo")
    }

    /// Nota del repo `demo` con estas líneas bajo `## Reglas duras`.
    fn proyecto(&self, lineas: &str) {
        std::fs::write(
            self.kb().join("projects/demo.md"),
            format!("# demo\n\n## Reglas duras\n{lineas}\n## Otra\n"),
        )
        .unwrap();
    }

    fn global(&self, lineas: &str) {
        std::fs::create_dir_all(self.kb().join("core")).unwrap();
        std::fs::write(
            self.kb().join("core/reglas-duras.md"),
            format!("# g\n\n## Reglas duras\n{lineas}\n"),
        )
        .unwrap();
    }

    fn exo(&self, args: &[&str], stdin: &str) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_exo"));
        cmd.args(args);
        for k in [
            "EXO_KB_NAME",
            "EXO_DB",
            "EXO_INDEX",
            "CDPATH",
            "EXO_HOOK_PANIC",
        ] {
            cmd.env_remove(k);
        }
        let home = self.dir.path().join("home");
        let mut hijo = cmd
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("EXO_CONFIG", self.dir.path().join("config.toml"))
            .env("EXO_STATE_DIR", self.dir.path().join("estado"))
            .env("EXO_KB", self.kb())
            .env("GIT_CEILING_DIRECTORIES", self.dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        hijo.stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        hijo.wait_with_output().unwrap()
    }

    fn rules(&self) -> Value {
        let kb = self.kb();
        let repo = self.repo();
        let o = self.exo(
            &[
                "rules",
                "--kb",
                kb.to_str().unwrap(),
                "--cwd",
                repo.to_str().unwrap(),
                "--json",
            ],
            "",
        );
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<Value>(&o.stdout).unwrap()["data"].clone()
    }

    fn coverage(&self) -> Value {
        let kb = self.kb();
        let o = self.exo(
            &[
                "rules",
                "--coverage",
                "--json",
                "--kb",
                kb.to_str().unwrap(),
            ],
            "",
        );
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<Value>(&o.stdout).unwrap()["data"].clone()
    }

    /// Salida del hook `PreToolUse` para esta llamada; `Null` si deja pasar sin decir nada.
    fn pre(&self, agente: &str, tool: &str, input: Value) -> Value {
        self.pre_en("s1", agente, tool, input)
    }

    fn pre_en(&self, sesion: &str, agente: &str, tool: &str, input: Value) -> Value {
        let ev = json!({
            "session_id": sesion, "cwd": self.repo(), "agent_id": agente,
            "tool_name": tool, "tool_input": input,
        });
        let o = self.exo(&["hook", "claude", "PreToolUse"], &ev.to_string());
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        if o.stdout.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&o.stdout).unwrap()
        }
    }

    fn bash(&self, cmd: &str) -> Value {
        self.pre("", "Bash", json!({ "command": cmd }))
    }

    fn edit(&self, rel: &str) -> Value {
        self.pre("", "Edit", json!({ "file_path": self.repo().join(rel) }))
    }

    /// search-first avisa una vez por sesión en el primer `Edit`/`Agent`, y mientras otro guard
    /// dice algo `regla-cuando` no corre: se gasta aquí con una edición que no casa con nada.
    fn gasta_search_first(&self) {
        let v = self.edit("nada.md");
        assert!(v.to_string().contains("consultado la KB"), "{v}");
    }

    fn reflex(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("estado/reflex-log.jsonl")).unwrap_or_default()
    }
}

fn aviso(v: &Value) -> &str {
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or("")
}

fn deny(v: &Value) -> &str {
    if v["hookSpecificOutput"]["permissionDecision"] == "deny" {
        v["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap_or("")
    } else {
        ""
    }
}

fn textos(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("no es lista: {v}"))
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn rules_separa_las_reglas_con_disparador() {
    let m = Mundo::nuevo();
    m.proyecto(&format!(
        "- {COMMIT}\n  check: juicio\n  cuando: {CUANDO_COMMIT}\n- Sin disparador.\n"
    ));
    m.global("- Con agentes concurrentes, worktrees.\n  cuando: agente\n  check: juicio\n- Global llana.\n");
    let d = m.rules();
    assert_eq!(textos(&d["rules"]), ["Sin disparador."]);
    assert_eq!(textos(&d["global"]), ["Global llana."]);
    assert_eq!(
        d["triggered"],
        json!([
            {"rule": "Con agentes concurrentes, worktrees.", "when": "agente", "scope": "global"},
            {"rule": COMMIT, "when": CUANDO_COMMIT, "scope": "project"},
        ])
    );
    assert_eq!(d["invalid_triggers"], json!([]));
    assert_eq!(d["ignored_lines"], json!([]));
    // Las dos sublíneas valen en cualquier orden: el `check:` no queda huérfano.
    let c = m.coverage();
    assert_eq!(c["totales"]["juicio"], 2, "{c}");
    assert_eq!(c["totales"]["con_disparador"], 2, "{c}");
}

#[test]
fn shell_deniega_una_vez_con_esa_regla_y_ninguna_otra() {
    let m = Mundo::nuevo();
    m.proyecto(&format!(
        "- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n- Otra regla llana.\n"
    ));
    let v = m.bash("git -C . commit -m x");
    assert!(deny(&v).contains(COMMIT), "{v}");
    assert!(!deny(&v).contains("Otra regla llana"), "{v}");
    assert!(deny(&v).contains("repítela tal cual"), "{v}");
    assert_eq!(m.bash("git -C . commit -m x"), Value::Null);
    let log = m.reflex();
    assert_eq!(log.matches("\"regla-cuando\"").count(), 1, "{log}");
    assert!(log.contains("modo=deny clase=shell"), "{log}");
}

#[test]
fn no_entrega_si_no_casa_ni_por_texto_citado() {
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    m.global("- Antes de subir, mira la CI.\n  cuando: shell ^git\\b.*\\bpush\\b\n");
    assert_eq!(m.bash("ls"), Value::Null);
    assert_eq!(m.bash("echo \"git commit\""), Value::Null);
    assert_eq!(
        m.bash("echo 'git commit'; grep -r \"git push\" ."),
        Value::Null
    );
    assert_eq!(
        m.bash("cat <<'EOF'\ngit commit\ngit push\nEOF"),
        Value::Null
    );
    assert_eq!(
        m.bash("gh issue create --body \"al hacer git commit falla el git push\""),
        Value::Null
    );
    // Un mensaje de commit que cita otro comando dispara la regla del commit, no la del push.
    let v = m.bash("cd sub && FOO=1 sudo git -C . commit -m \"revierte el git push\"");
    assert!(deny(&v).contains(COMMIT), "{v}");
    assert!(!v.to_string().contains("mira la CI"), "{v}");
    assert_eq!(m.bash("git commit -m 'otro git push'"), Value::Null);
    m.gasta_search_first();
    assert_eq!(m.edit("git-commit.md"), Value::Null);
    // Canario: lo citado no gastó la entrega del push, que sigue pendiente.
    assert!(deny(&m.bash("true | git push origin main")).contains("mira la CI"));
}

#[test]
fn lo_que_ejecuta_un_shell_entre_comillas_si_cuenta() {
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    assert!(deny(&m.bash("bash -c \"git commit -m x\"")).contains(COMMIT));
    // Ni una opción citada ni una sustitución en medio parten el comando, y lo de dentro de
    // la sustitución es un comando más.
    for cmd in [
        "git -c \"user.name=x\" commit -m y",
        "git -C \"$(pwd)\" commit -m y",
        "git -C `pwd` commit -m y",
        "echo \"$(git commit -m y)\"",
    ] {
        let m = Mundo::nuevo();
        m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
        assert!(deny(&m.bash(cmd)).contains(COMMIT), "{cmd}");
    }
}

#[test]
fn hallazgos_de_la_revision() {
    let commit = |cmd: &str| {
        let m = Mundo::nuevo();
        m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
        m.bash(cmd)
    };
    // Una continuación de línea no parte el comando.
    assert!(deny(&commit("git -C . \\\n  commit -m y")).contains(COMMIT));
    // Lo que ejecuta otro shell cuenta, con sus separadores.
    assert!(deny(&commit("ssh host 'cd r && git commit -m x'")).contains(COMMIT));
    assert!(deny(&commit("bash -c \"cd r; git commit -m x\"")).contains(COMMIT));
    // Palabras de control delante del comando.
    assert!(deny(&commit("if git commit -m x; then echo ok; fi")).contains(COMMIT));
    // Una cita que nadie ejecuta no cuenta, aunque otra cita nombre un shell ni aunque haya
    // texto suelto detrás.
    for cmd in [
        "gh issue create --title \"Fallo en bash\" --body \"git commit falla\"",
        "gh issue create --title 'Fallo en bash' --body 'git commit falla'",
        "echo \"x\" git commit",
        "grep -rn \"foo\" git commit",
    ] {
        assert_eq!(commit(cmd), Value::Null, "{cmd}");
    }
}

#[test]
fn hallazgos_de_la_segunda_revision() {
    let llama = |tool: &str, cmd: &str| {
        let m = Mundo::nuevo();
        m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
        m.pre("", tool, json!({ "command": cmd }))
    };
    // Se ejecutan: un shell dentro de una sustitución entre comillas, tras una comilla
    // escapada, o una ruta que se llama como un shell delante de un argumento citado.
    for cmd in [
        "out=\"$(ssh host 'git commit -m x')\"",
        "echo \"$(bash -c \"git commit -m x\")\"",
        "X=\"a\\\"b\" bash -c \"git commit -m x\"",
        "git -C /srv/bash -c \"user.name=x\" commit -m y",
        "env SHELL=/bin/bash git -C \"/a b\" commit -m y",
        "bash -c \"cd r; git commit -m x\" 'y'",
        // Una continuación de línea dentro de lo que ejecuta otro shell.
        "bash -lc 'git -C /x \\\n  commit -m y'",
        "ssh host 'git -C /x \\\ncommit -m y'",
        "bash -c \"git -C /x \\\ncommit -m y\"",
        "bash <<'EOF'\ngit -C /x \\\n  commit -m y\nEOF",
        "# nota \\\ngit commit -m x",
    ] {
        assert!(deny(&llama("Bash", cmd)).contains(COMMIT), "{cmd}");
    }
    // En PowerShell `\` es parte de la ruta, no una continuación.
    assert!(deny(&llama("PowerShell", "cd C:\\repo\\\ngit commit -m x")).contains(COMMIT));
    // No se ejecutan: el cuerpo de un PR o de una issue, aunque el título nombre un shell.
    for cmd in [
        "gh pr create --title \"Arregla bash\" --body \"$(cat <<'EOF'\nPasos:\ngit commit -m x\nEOF\n)\"",
        "gh issue create --title \"Fallo en bash\" --body-file - <<'EOF'\ngit commit falla\nEOF",
        "gh issue create --title \"usa \\\"bash -c\\\" aqui\" --body \"git commit falla\"",
    ] {
        assert_eq!(llama("Bash", cmd), Value::Null, "{cmd}");
    }
}

#[test]
fn un_cuando_vacio_avisa_y_un_check_roto_con_disparador_tambien() {
    let m = Mundo::nuevo();
    m.proyecto("- Vacía.\n  cuando:\n  check: juicio\n- Con check roto.\n  check: no/existe.sh\n  cuando: agente\n");
    let d = m.rules();
    assert_eq!(textos(&d["rules"]), ["Vacía."]);
    assert_eq!(d["invalid_triggers"][0]["rule"], "Vacía.", "{d}");
    assert_eq!(d["ignored_lines"], json!([]), "{d}");
    assert_eq!(d["missing_checks"][0]["check"], "no/existe.sh", "{d}");
    assert_eq!(m.coverage()["totales"]["juicio"], 1);
}

#[test]
fn codex_y_powershell_tambien_entregan() {
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    let ev = |sesion: &str, tool: &str| {
        json!({
            "session_id": sesion, "cwd": m.repo(),
            "tool_name": tool, "tool_input": { "command": "git commit -m x" },
        })
        .to_string()
    };
    let o = m.exo(&["hook", "codex", "PreToolUse"], &ev("c1", "Bash"));
    assert!(String::from_utf8_lossy(&o.stdout).contains(COMMIT));
    let o = m.exo(&["hook", "claude", "PreToolUse"], &ev("p1", "PowerShell"));
    assert!(String::from_utf8_lossy(&o.stdout).contains(COMMIT));
}

#[test]
fn fichero_avisa_con_la_ruta_relativa_al_repo_y_nunca_deniega() {
    let m = Mundo::nuevo();
    m.proyecto("- Los componentes llevan test.\n  cuando: fichero ^src/.*\\.tsx$\n");
    // Mientras search-first avisa, la regla espera sin gastarse.
    let v = m.edit("src/a.tsx");
    assert!(aviso(&v).contains("consultado la KB"), "{v}");
    assert!(!aviso(&v).contains("llevan test"), "{v}");
    assert_eq!(m.edit("src/a.rs"), Value::Null);
    assert_eq!(m.edit("otra/src/a.tsx"), Value::Null);
    assert_eq!(m.bash("touch src/a.tsx"), Value::Null);
    let v = m.edit("src/a.tsx");
    assert!(aviso(&v).contains("Los componentes llevan test."), "{v}");
    assert_eq!(deny(&v), "");
    assert!(m.reflex().contains("modo=steer clase=fichero"));
    assert_eq!(m.edit("src/b.tsx"), Value::Null);
}

#[test]
fn una_regla_por_llamada_en_orden_global_y_luego_proyecto() {
    let m = Mundo::nuevo();
    m.global("- Regla global de git.\n  cuando: shell ^git\\b\n");
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    let v1 = m.bash("git commit -m x");
    assert!(deny(&v1).contains("Regla global de git."), "{v1}");
    assert!(!deny(&v1).contains(COMMIT), "{v1}");
    let v2 = m.bash("git commit -m x");
    assert!(deny(&v2).contains(COMMIT), "{v2}");
    assert!(!deny(&v2).contains("Regla global de git."), "{v2}");
    assert_eq!(m.bash("git commit -m x"), Value::Null);
}

#[test]
fn cada_agente_recibe_la_suya_y_agente_dispara_al_lanzar_uno() {
    let m = Mundo::nuevo();
    m.proyecto(&format!(
        "- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n- Con agentes concurrentes, worktrees.\n  cuando: agente\n"
    ));
    assert!(deny(&m.bash("git commit -m x")).contains(COMMIT));
    let cmd = json!({ "command": "git commit -m x" });
    assert!(deny(&m.pre("a1", "Bash", cmd.clone())).contains(COMMIT));
    assert_eq!(m.pre("a1", "Bash", cmd), Value::Null);
    assert!(m.reflex().contains("\"agent_id\":\"a1\""), "{}", m.reflex());
    m.gasta_search_first();
    let v = m.pre("", "Agent", json!({ "prompt": "haz algo" }));
    assert!(deny(&v).contains("worktrees"), "{v}");
    assert_eq!(
        m.pre("", "Task", json!({ "prompt": "y otra" })),
        Value::Null
    );
}

#[test]
fn un_cuando_invalido_deja_la_regla_en_el_bloque_y_avisa() {
    let m = Mundo::nuevo();
    m.proyecto(
        "- Regex rota.\n  cuando: shell (\n- Clase rara.\n  cuando: correo x\n- Sin regex.\n  cuando: shell\n- Agente con texto.\n  cuando: agente x\n",
    );
    let d = m.rules();
    assert_eq!(
        textos(&d["rules"]),
        [
            "Regex rota.",
            "Clase rara.",
            "Sin regex.",
            "Agente con texto."
        ]
    );
    assert_eq!(d["triggered"], json!([]));
    assert_eq!(d["invalid_triggers"].as_array().unwrap().len(), 4, "{d}");
    assert_eq!(d["invalid_triggers"][0]["rule"], "Regex rota.");
    assert_eq!(d["invalid_triggers"][0]["when"], "shell (");
    // Texto: avisa por stderr nombrando la regla, y sale 0.
    let (kb, repo) = (m.kb(), m.repo());
    let o = m.exo(
        &[
            "rules",
            "--kb",
            kb.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
        ],
        "",
    );
    assert!(o.status.success());
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ok demo: 4 reglas\n");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("Regex rota.") && err.contains("cuando: shell ("),
        "{err}"
    );
    assert_eq!(m.bash("git commit -m ("), Value::Null);
    m.gasta_search_first();
    assert_eq!(m.pre("", "Agent", json!({ "prompt": "x" })), Value::Null);
}

#[test]
fn un_cuando_global_invalido_avisa_aunque_el_repo_no_tenga_nota() {
    let m = Mundo::nuevo();
    m.global("- Global rota.\n  cuando: shell (\n");
    let (kb, repo) = (m.kb(), m.repo());
    let o = m.exo(
        &[
            "rules",
            "--kb",
            kb.to_str().unwrap(),
            "--cwd",
            repo.to_str().unwrap(),
        ],
        "",
    );
    assert!(o.status.success());
    assert_eq!(String::from_utf8_lossy(&o.stdout), "skip demo: sin_nota\n");
    assert!(String::from_utf8_lossy(&o.stderr).contains("Global rota."));
}

#[test]
fn el_tope_no_cuenta_las_reglas_con_disparador() {
    let m = Mundo::nuevo();
    let llanas = |n: usize| {
        (1..=n)
            .map(|i| format!("- Regla {i}.\n"))
            .collect::<String>()
    };
    let con = "- A.\n  cuando: agente\n- B.\n  cuando: agente\n- C.\n  cuando: agente\n";
    m.proyecto(&format!("{}{con}", llanas(10)));
    let d = m.rules();
    assert_eq!(d["truncated"], 0);
    assert_eq!(d["rules"].as_array().unwrap().len(), 10);
    assert_eq!(d["triggered"].as_array().unwrap().len(), 3);
    let nota = &m.coverage()["notas"][0];
    assert_eq!(nota["estado"], "al_cap", "{nota}");
    assert_eq!(nota["reglas"], 13, "{nota}");
    assert_eq!(nota["con_disparador"], 3, "{nota}");
    let kb = m.kb();
    let check = |m: &Mundo| m.exo(&["rules", "--check", "--kb", kb.to_str().unwrap()], "");
    assert_eq!(check(&m).status.code(), Some(0));
    // Canario: once llanas siguen siendo exceso, y el mensaje cuenta las del bloque.
    m.proyecto(&format!("{}{con}", llanas(11)));
    let o = check(&m);
    assert_eq!(o.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&o.stdout).contains("tiene 11 reglas duras"));
}

#[test]
fn una_nota_con_todas_sus_reglas_con_disparador_no_es_una_seccion_vacia() {
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    let d = m.rules();
    assert_eq!(d["status"], "ok", "{d}");
    assert_eq!(d["rules"], json!([]));
    assert_eq!(d["triggered"].as_array().unwrap().len(), 1);
    let ss = json!({ "session_id": "s1", "cwd": m.repo(), "source": "startup" });
    let o = m.exo(
        &["hook", "claude", "SessionStart", "--min", "0.19.0"],
        &ss.to_string(),
    );
    let salida = String::from_utf8_lossy(&o.stdout);
    assert!(!salida.contains("sin reglas de proyecto"), "{salida}");
    assert!(deny(&m.bash("git commit -m x")).contains(COMMIT));
}

#[test]
fn tras_compactar_la_regla_vuelve_a_entregarse() {
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    assert!(deny(&m.bash("git commit -m x")).contains(COMMIT));
    assert_eq!(m.bash("git commit -m x"), Value::Null);
    let ss = json!({ "session_id": "s1", "cwd": m.repo(), "source": "compact" });
    let o = m.exo(
        &["hook", "claude", "SessionStart", "--min", "0.19.0"],
        &ss.to_string(),
    );
    assert!(o.status.success());
    assert!(deny(&m.bash("git commit -m x")).contains(COMMIT));
    // Canario: otra sesión no se ve afectada por el borrado.
    let cmd = json!({ "command": "git commit -m x" });
    assert!(deny(&m.pre_en("s2", "", "Bash", cmd.clone())).contains(COMMIT));
    let ss = json!({ "session_id": "s1", "cwd": m.repo(), "source": "compact" });
    m.exo(
        &["hook", "claude", "SessionStart", "--min", "0.19.0"],
        &ss.to_string(),
    );
    assert_eq!(m.pre_en("s2", "", "Bash", cmd), Value::Null);
}

#[test]
fn si_otro_guard_decide_la_regla_espera_sin_gastarse() {
    let m = Mundo::nuevo();
    m.proyecto("- El stash es de todos.\n  cuando: shell ^git\\b.*\\bstash\\b\n");
    let v = m.bash("git stash");
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "ask", "{v}");
    assert!(!v.to_string().contains("El stash es de todos."), "{v}");
    let v = m.bash("git stash list");
    assert!(deny(&v).contains("El stash es de todos."), "{v}");
}

#[test]
fn sin_donde_apuntar_la_entrega_avisa_y_nunca_deniega() {
    // Sin `session_id` no hay a quién apuntársela.
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    let cmd = json!({ "command": "git commit -m x" });
    for _ in 0..2 {
        let v = m.pre_en("", "", "Bash", cmd.clone());
        assert!(aviso(&v).contains(COMMIT), "{v}");
        assert_eq!(deny(&v), "");
    }
    // Estado no escribible (aquí, un fichero donde iría el directorio): un deny se repetiría
    // en cada reintento y bloquearía todos los commits de la sesión.
    let m = Mundo::nuevo();
    m.proyecto(&format!("- {COMMIT}\n  cuando: {CUANDO_COMMIT}\n"));
    std::fs::write(m.dir.path().join("estado"), "").unwrap();
    for _ in 0..2 {
        let v = m.bash("git commit -m x");
        assert!(aviso(&v).contains(COMMIT), "{v}");
        assert_eq!(deny(&v), "");
    }
}

#[test]
fn sin_ningun_cuando_nada_cambia() {
    let m = Mundo::nuevo();
    m.global("- Global llana.\n");
    m.proyecto("- Una.\n  check: juicio\n- Dos.\n");
    let d = m.rules();
    assert_eq!(textos(&d["rules"]), ["Una.", "Dos."]);
    assert_eq!(textos(&d["global"]), ["Global llana."]);
    assert_eq!(d["triggered"], json!([]));
    assert_eq!(d["ignored_lines"], json!([]));
    assert_eq!(m.coverage()["totales"].get("con_disparador"), None);
    assert_eq!(m.bash("git commit -m x"), Value::Null);
    let v = m.bash("cd /tmp && git status");
    assert_eq!(
        v["hookSpecificOutput"]["updatedInput"]["command"],
        "git -C /tmp status"
    );
}
