use exo::hook::evento::{Clase, Decision, Entorno, Evento, EventoKind, Harness, Tool};
use exo::hook::guards::estado_compartido::estado_compartido;
use exo::hook::reflex::lee_cola;
use serde_json::json;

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

fn ev(nombre: &str, cmd: &str) -> Evento {
    let input = json!({"command": cmd});
    Evento {
        harness: Harness::Claude,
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
            clase: Clase::Shell,
            input,
            command: Some(cmd.into()),
            paths: vec![],
        }),
    }
}

fn decide(cmd: &str) -> Decision {
    let d = tempfile::tempdir().unwrap();
    estado_compartido(&ev("Bash", cmd), &entorno(&d))
}

#[test]
fn pide_confirmacion_ante_lo_que_muta_estado_compartido() {
    for cmd in [
        "git stash",
        "git stash pop",
        "git stash push -u -m wip",
        "git stash drop",
        "git stash clear",
        "git -C /r stash push -m x",
        "git checkout -- a.txt",
        "git checkout HEAD~1 -- a.txt",
        "git checkout .",
        "git checkout -f main",
        "git restore a.txt",
        "git restore --staged --worktree a.txt",
        "git restore -W -S a.txt",
        "git reset --hard",
        "git reset --hard HEAD~1",
        "git clean -fd",
        "git clean -xdf",
        "git clean --force",
        "git status && git stash",
        "cd /r; git stash",
        "git --no-pager -c core.x=y stash",
        "FOO=1 git stash",
        "git status\ngit reset --hard",
        "git commit -m x || git stash",
        "git -C \"$(git rev-parse --show-toplevel)\" stash",
        "git -C $(pwd) reset --hard",
        "for f in a b; do git checkout -- \"$f\"; done",
        "if true; then git stash; fi",
        "! git stash",
        "(git stash)",
        "git --git-dir /r/.git stash",
        "x=`git stash`",
        "out=$(git stash 2>&1)",
        "echo $(git stash pop)",
        "x=$(git reset --hard)",
        "echo \"$(cd /r && git -C \"$(pwd)\" stash)\"",
    ] {
        match decide(cmd) {
            Decision::Ask(r) => {
                assert!(
                    r.contains("`git "),
                    "{cmd}: la razón nombra el comando: {r}"
                );
                assert!(
                    r.contains("worktree"),
                    "{cmd}: la razón nombra la alternativa: {r}"
                );
            }
            otra => panic!("{cmd}: esperaba Ask, vino {otra:?}"),
        }
    }
}

#[test]
fn deja_pasar_lo_que_solo_lee_o_no_toca_el_arbol() {
    for cmd in [
        "git stash list",
        "git stash show -p",
        "git restore --staged a.txt",
        "git restore -S a.txt",
        "git checkout main",
        "git checkout -b nueva",
        "git reset --soft HEAD~1",
        "git reset HEAD a.txt",
        "git clean -n",
        "git clean -fn",
        "git clean --dry-run -f",
        "git status",
        "echo \"git stash\"",
        "ls -la",
        "",
        "grep -rn 'git reset --hard' docs",
        "x=$(git rev-parse HEAD); git log $x",
    ] {
        assert_eq!(decide(cmd), Decision::Allow, "{cmd}");
    }
}

#[test]
fn la_razon_muestra_la_sustitucion_y_no_un_marcador() {
    match decide("git -C \"$(git rev-parse --show-toplevel)\" stash") {
        Decision::Ask(r) => assert!(r.starts_with("`git -C \"$(…)\" stash`"), "{r}"),
        otra => panic!("{otra:?}"),
    }
}

#[test]
fn powershell_tambien_y_registra_en_el_reflex_log() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(&d);
    assert!(matches!(
        estado_compartido(&ev("PowerShell", "git stash"), &en),
        Decision::Ask(_)
    ));
    let cola = lee_cola(&en, 10);
    assert_eq!(cola.len(), 1);
    assert_eq!(cola[0]["reflex"], "estado-compartido-ask");
    assert_eq!(cola[0]["payload"], "git stash");
}

#[test]
fn tool_que_no_es_shell_no_actua() {
    let d = tempfile::tempdir().unwrap();
    let mut e = ev("Bash", "git stash");
    e.tool.as_mut().unwrap().clase = Clase::FileEdit;
    assert_eq!(estado_compartido(&e, &entorno(&d)), Decision::Allow);
}
