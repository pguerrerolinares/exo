//! Volcado del entorno: el guard secretos deniega lo que imprime todas las variables.
use exo::hook::evento::{Clase, Decision, Entorno, Evento, EventoKind, Harness, Tool};
use exo::hook::guards::entorno_volcado::volcado;
use exo::hook::guards::secretos::secretos;
use exo::hook::reflex::lee_cola;
use serde_json::json;

#[test]
fn deniega_lo_que_imprime_el_entorno_entero() {
    for cmd in [
        // El comando real que filtró las claves, y su forma habitual.
        "export $(grep -v '^#' .env.example 2>/dev/null | grep DATABASE_URL | head -1) 2>/dev/null",
        "cd x && export $(cat .env | xargs); pytest",
        "export `cat .env`",
        "env",
        "env | sort",
        "env | grep -i key",
        "env | grep -v PATH",
        "env | grep = | sort",
        "env 2>&1 | head",
        "FOO=1 env",
        "sudo env",
        "sudo -E env",
        "sudo -u x env",
        "timeout 5 env",
        "V=$(grep X f | head -1); export $V",
        "export ${V}",
        "bash -c set",
        "env | awk -F= '{print $1, $2}'",
        "env | sed -n '/KEY=.*/p'",
        "env FOO=1",
        "env -u HOME",
        "/usr/bin/env",
        "printenv",
        "printenv | sort",
        "export",
        "export -p",
        "set",
        "set | grep TOKEN",
        "(set -o posix; set)",
        "declare -p",
        "declare -x",
        "typeset -x",
        "env > /tmp/a.txt",
        "x=$(env); echo \"$x\"",
        "cat /proc/self/environ | tr '\\0' '\\n'",
        "tr '\\0' '\\n' < /proc/$PID/environ",
        "bash -c env",
        "bash -lc 'cd x; env'",
        "bash <<'E'\ncd x\nenv\nE",
        "docker exec app env",
        "docker compose exec -T app printenv | sort",
        "ssh host env",
        "if true; then env; fi",
        "{ env; }",
        "ls\nenv\nls",
    ] {
        assert!(volcado(cmd, false).is_some(), "debía denegar: {cmd}");
    }
}

#[test]
fn deja_pasar_lo_que_no_imprime_valores_o_no_es_un_volcado() {
    for cmd in [
        "env FOO=1 cargo test",
        "env -i bash",
        "env -u GIT_DIR git status",
        "/usr/bin/env python3 x.py",
        "env --version",
        "printenv HOME",
        "export FOO=1",
        "export FOO",
        "export PATH=\"$(pwd):$PATH\"",
        "export FOO=$(cat f)",
        "export $(cat .env | xargs) >/dev/null",
        "set -euo pipefail",
        "set -- $(ls)",
        "set -a; . ./.env; set +a",
        "declare -A m",
        "declare -p NOMBRE",
        "env | cut -s -d= -f1",
        "env | sort | cut -d'=' -f1",
        "env | cut -f1 -d=",
        "ssh h 'env | cut -s -d= -f1'",
        "docker exec app sh -c 'env | cut -s -d= -f1'",
        "env | wc -l",
        "env | rg '^EXO_'",
        "env FOO=1 $CMD",
        "arr=(env)",
        "docker exec app ls env",
        "docker run --rm img which env",
        "ssh h ls env",
        "sudo -u x env FOO=1 cmd",
        "env | grep -c EXO_",
        "env | grep -q '^CI='",
        "env | sed 's/=.*//'",
        "env | awk -F= '{print $1}'",
        "env >/dev/null",
        // Formas reales de dos semanas de transcripts.
        "env | grep -iE '^(UV_|DATABASE|E2E)'",
        "env | grep -E '^E2E_'",
        "env | grep -iE 'TOKIKOM|API_KEY' | sed 's/=.*/=.../'",
        "docker exec $C sh -c 'env | grep -E \"^AGENTE_\" | sort'",
        "ssh h 'C=$(docker ps); docker exec $C sh -c \"env | grep -E \\\"^(AGENTE_|JEV_)\\\" | sort\"'",
        "tr '\\0' '\\n' </proc/$p/environ 2>/dev/null | grep -E '^(HOME|PWD)='",
        "ssh h 'python3 -' <<'E'\nd=defaultdict(set)\nE",
        "which env",
        "command -v env",
        "grep -rn env src",
        "grep -n '/proc/self/environ' src",
        "conda env list",
        "echo set",
        "git commit -m 'env'",
        "git commit -m \"uno\nenv\ndos\"",
        "cat > x.py <<'E'\nenv\nset\nE",
        "case $x in\n  env) echo a ;;\n  set) echo b ;;\nesac",
        "docker exec app env FOO=1 cmd",
        "docker run -e ENV=1 imagen cmd",
        "true # env",
    ] {
        assert_eq!(volcado(cmd, false), None, "no debía denegar: {cmd}");
    }
}

#[test]
fn powershell_mira_el_drive_env() {
    for cmd in ["Get-ChildItem Env:", "gci env: | sort", "ls Env:\\*"] {
        assert!(volcado(cmd, true).is_some(), "{cmd}");
    }
    for cmd in ["$env:PATH", "Get-Item Env:PATH", "ls envs"] {
        assert_eq!(volcado(cmd, true), None, "{cmd}");
    }
}

fn corre(cmd: &str) -> (Decision, Vec<serde_json::Value>) {
    let d = tempfile::tempdir().unwrap();
    let en = Entorno {
        state_dir: d.path().to_path_buf(),
        reflex_log: d.path().join("log.jsonl"),
        rutas: exo::state::Rutas::resuelve(std::path::Path::new("."), |_| None),
        seams: exo::state::Seams::resuelve(|_| None),
        cdpath_definido: false,
        panic_guard: None,
    };
    let input = json!({"command": cmd});
    let ev = Evento {
        harness: Harness::Claude,
        kind: EventoKind::PreToolUse,
        session_id: "s".into(),
        cwd: "/tmp/x".into(),
        agent_id: String::new(),
        agent_type: String::new(),
        source: String::new(),
        prompt: String::new(),
        crudo: json!({"tool_name": "Bash", "tool_input": input}).to_string(),
        tool: Some(Tool {
            nombre: "Bash".into(),
            clase: Clase::Shell,
            input,
            command: Some(cmd.into()),
            paths: vec![],
        }),
    };
    (secretos(&ev, &en), lee_cola(&en, 10))
}

#[test]
fn el_guard_deniega_con_salida_y_lo_registra() {
    let (d, cola) = corre("env | sort");
    let Decision::Deny(m) = d else {
        panic!("esperaba Deny: {d:?}")
    };
    assert!(m.contains("printenv NOMBRE"), "{m}");
    assert_eq!(cola[0]["reflex"], "secretos-entorno-deny");
}

/// La salida que anuncia la razón tiene que funcionar, y dejar rastro.
#[test]
fn la_marca_lo_permite_y_queda_registrada() {
    let (d, cola) = corre("env # exo:allow-secret");
    assert_eq!(d, Decision::Allow);
    assert_eq!(cola[0]["reflex"], "secretos-permitida");
}
