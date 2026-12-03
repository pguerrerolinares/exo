use exo::hook::evento::{Decision, Entorno, Evento, EventoKind, Harness, Tool, clasifica};
use exo::hook::guards::search_first::search_first;
use exo::hook::journal::{registra_tool, ruta};
use exo::hook::reflex::lee_cola;
use serde_json::json;

const AVISO: &str = "Reflejo search-first: aún no has consultado la KB en esta sesión. Mira el `Mapa de la KB` y lanza `exo search \"<tema>\"` o abre la nota por su ruta. Si de verdad no aplica, dilo en una línea y sigue.";
const DENY: &str = "Bloqueado una vez: aún no has consultado la KB en esta sesión. Mira el `Mapa de la KB` y lanza `exo search \"<tema>\"` o abre la nota por su ruta. Si de verdad no aplica, dilo en una línea y repite la acción: pasará.";
const KB: &str = "C:/proyectos/kb";

fn entorno_con(dir: &std::path::Path, bloqueo: bool) -> Entorno {
    let mut seams = exo::state::Seams::resuelve(|_| None);
    seams.exo_kb = Some(KB.into());
    seams.uso = Some(exo::config::Uso {
        mapa: true,
        compromiso: false,
        bloqueo,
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

/// Modo aviso (`bloqueo=false`): el comportamiento previo, con texto directivo.
fn entorno(dir: &std::path::Path) -> Entorno {
    entorno_con(dir, false)
}

fn evento(agent: &str, nombre: &str, input: serde_json::Value) -> Evento {
    let (clase, command, paths) = clasifica(nombre, &input);
    Evento {
        harness: Harness::Claude,
        kind: EventoKind::PreToolUse,
        session_id: "s".into(),
        cwd: "/x".into(),
        agent_id: agent.into(),
        agent_type: String::new(),
        source: String::new(),
        prompt: String::new(),
        crudo: String::new(),
        tool: Some(Tool {
            nombre: nombre.into(),
            clase,
            input,
            command,
            paths,
        }),
    }
}

fn edit(agent: &str) -> Evento {
    evento(agent, "Edit", json!({}))
}

fn bash(cmd: &str) -> Evento {
    evento("", "Bash", json!({ "command": cmd }))
}

fn log(en: &Entorno) -> Vec<(String, String)> {
    lee_cola(en, 50)
        .iter()
        .map(|v| {
            (
                v["reflex"].as_str().unwrap().to_string(),
                v["payload"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn search_first_edit_sin_path_tambien_avisa() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_avisa_sin_busqueda() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert_eq!(search_first(&edit(""), &en), Decision::Steer(AVISO.into()));
    assert_eq!(log(&en), vec![("search-first".into(), String::new())]);
}

#[test]
fn search_first_ok_con_busqueda_previa() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    registra_tool(&en, &bash("exo search --type hybrid x"), Some(true)).unwrap();
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
    assert_eq!(
        log(&en),
        vec![("search-first-ok".into(), "via=bash".into())]
    );
}

#[test]
fn search_first_una_vez_por_sesion() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
    assert_eq!(log(&en).len(), 1);
}

#[test]
fn search_first_en_subagente_calla() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert_eq!(search_first(&edit("sub1"), &en), Decision::Allow);
    assert!(log(&en).is_empty());
    assert!(!ruta(&en, Harness::Claude, "s").exists());
    // El subagente no consume el aviso del padre.
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_journal_ilegible() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    // Un directorio donde va el journal: `lee` da Err y `registra_warn` también.
    std::fs::create_dir_all(ruta(&en, Harness::Claude, "s")).unwrap();
    assert_eq!(search_first(&edit(""), &en), Decision::Steer(AVISO.into()));
    assert_eq!(
        log(&en),
        vec![("search-first".into(), "motivo=journal-ilegible".into())]
    );
    // Sin journal legible no hay forma de ver el warn: la 2ª llamada vuelve a avisar.
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_no_aplica_a_bash() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert_eq!(search_first(&bash("ls"), &en), Decision::Allow);
    assert!(log(&en).is_empty());
    assert!(!ruta(&en, Harness::Claude, "s").exists());
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_regex_literal() {
    let casa = |cmd: &str| {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(d.path());
        registra_tool(&en, &bash(cmd), Some(true)).unwrap();
        search_first(&edit(""), &en) == Decision::Allow
    };
    assert!(casa("exo.exe search x"));
    assert!(casa("/usr/bin/exo targets"));
    assert!(casa("echo exo search"));
    assert!(!casa("exo searchx"));
    assert!(!casa("noexo search"));
}

fn powershell(cmd: &str) -> Evento {
    evento("", "PowerShell", json!({ "command": cmd }))
}

fn read(p: &str) -> Evento {
    evento("", "Read", json!({ "file_path": p }))
}

#[test]
fn search_first_solo_cuenta_shell_y_read() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    // Un warn de otro código con `exo search` no cuenta, ni un Edit con ese comando.
    exo::hook::journal::registra_warn(&en, &bash("exo search x"), "otro").unwrap();
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_powershell_cuenta() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    registra_tool(&en, &powershell("exo search x"), Some(true)).unwrap();
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
    assert_eq!(
        log(&en),
        vec![("search-first-ok".into(), "via=powershell".into())]
    );
}

#[test]
fn search_first_recall_query_cuenta() {
    let casa = |cmd: &str| {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(d.path());
        registra_tool(&en, &powershell(cmd), Some(true)).unwrap();
        search_first(&edit(""), &en) == Decision::Allow
    };
    assert!(casa("exo recall --query x"));
    assert!(casa("exo.exe recall --limit 3 --query=x"));
    assert!(!casa("exo recall"));
    assert!(!casa("exo recall --queryx"));
}

#[test]
fn search_first_read_bajo_kb_cuenta_en_variantes_de_ruta() {
    for ruta in [
        r"C:\proyectos\kb\core\doctrina.md",
        "C:/proyectos/kb/core/doctrina.md",
        "/c/proyectos/kb/core/doctrina.md",
        r"c:\Proyectos\KB\core\doctrina.md",
        "/mnt/c/proyectos/kb/core/doctrina.md",
    ] {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(d.path());
        registra_tool(&en, &read(ruta), Some(true)).unwrap();
        assert_eq!(search_first(&edit(""), &en), Decision::Allow, "{ruta}");
        assert_eq!(
            log(&en),
            vec![("search-first-ok".into(), "via=read".into())],
            "{ruta}"
        );
    }
}

#[test]
fn search_first_read_fuera_de_kb_no_cuenta() {
    for ruta in [
        r"C:\proyectos\kb-otra\a.md",
        "C:/proyectos/homework/exo/README.md",
        "/c/proyectos/kbx/a.md",
        "D:/proyectos/kb/a.md",
    ] {
        let d = tempfile::tempdir().unwrap();
        let en = entorno(d.path());
        registra_tool(&en, &read(ruta), Some(true)).unwrap();
        assert!(
            matches!(search_first(&edit(""), &en), Decision::Steer(_)),
            "{ruta}"
        );
    }
}

#[test]
fn search_first_bloqueo_deniega_una_vez_y_el_segundo_intento_pasa() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno_con(d.path(), true);
    assert_eq!(search_first(&edit(""), &en), Decision::Deny(DENY.into()));
    assert_eq!(log(&en), vec![("search-first-deny".into(), String::new())]);
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
    assert_eq!(log(&en).len(), 1);
}

#[test]
fn search_first_bloqueo_con_consulta_previa_no_deniega() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno_con(d.path(), true);
    registra_tool(&en, &read("C:/proyectos/kb/core/a.md"), Some(true)).unwrap();
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
}

#[test]
fn search_first_bloqueo_con_journal_ilegible_no_deniega() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno_con(d.path(), true);
    std::fs::create_dir_all(ruta(&en, Harness::Claude, "s")).unwrap();
    // El warn no se puede registrar: denegar bloquearía en bucle.
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

fn evento_cwd(cwd: &str, input: serde_json::Value) -> Evento {
    let mut e = evento("", "Edit", input);
    e.cwd = cwd.into();
    e
}

#[test]
fn search_first_read_relativo_se_resuelve_contra_el_cwd() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    // El Read se registra con su cwd de origen: la ruta relativa cuenta si el cwd es la KB.
    registra_tool(&en, &read("projects/a.md"), Some(true)).unwrap();
    let ev = evento_cwd("C:/proyectos/kb", json!({}));
    assert_eq!(search_first(&ev, &en), Decision::Allow);
}

/// El caso normal: la sesión corre en el repo de un proyecto y abre la nota por su ruta
/// absoluta (raíz del mapa + ruta relativa).
#[test]
fn search_first_read_absoluto_bajo_la_kb_cuenta_desde_otro_cwd() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    let mut r = read("C:/proyectos/kb/projects/a.md");
    r.cwd = "C:/proyectos/repo".into();
    registra_tool(&en, &r, Some(true)).unwrap();
    let ev = evento_cwd("C:/proyectos/repo", json!({}));
    assert_eq!(search_first(&ev, &en), Decision::Allow);
    assert_eq!(
        log(&en),
        vec![("search-first-ok".into(), "via=read".into())]
    );
}

/// La ruta del mapa tal cual, sin la raíz, se resuelve contra el repo y no cuenta.
#[test]
fn search_first_read_relativo_desde_otro_cwd_no_cuenta() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    let mut r = read("projects/a.md");
    r.cwd = "C:/proyectos/repo".into();
    registra_tool(&en, &r, Some(true)).unwrap();
    let ev = evento_cwd("C:/proyectos/repo", json!({}));
    assert!(matches!(search_first(&ev, &en), Decision::Steer(_)));
}

#[test]
fn search_first_read_con_puntos_fuera_de_kb_no_cuenta() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    registra_tool(&en, &read("C:/proyectos/kb/../otra/a.md"), Some(true)).unwrap();
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
}

#[test]
fn search_first_journal_no_escribible_degrada_a_aviso() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno_con(d.path(), true);
    // Journal legible pero de solo lectura: el warn no se puede registrar.
    registra_tool(&en, &bash("ls"), Some(true)).unwrap();
    let p = ruta(&en, Harness::Claude, "s");
    let mut perm = std::fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&p, perm).unwrap();
    if std::fs::OpenOptions::new().append(true).open(&p).is_ok() {
        return; // root o FS sin permisos: no se puede provocar el fallo
    }
    for _ in 0..2 {
        assert_eq!(search_first(&edit(""), &en), Decision::Steer(AVISO.into()));
    }
    assert_eq!(
        log(&en)[0],
        ("search-first".into(), "motivo=journal-no-escribible".into())
    );
}

#[test]
fn search_first_centinela_evita_leer_el_journal() {
    let d = tempfile::tempdir().unwrap();
    let en = entorno(d.path());
    assert!(matches!(search_first(&edit(""), &en), Decision::Steer(_)));
    // Con la marca escrita, ni un journal ilegible se consulta.
    std::fs::remove_file(ruta(&en, Harness::Claude, "s")).unwrap();
    std::fs::create_dir_all(ruta(&en, Harness::Claude, "s")).unwrap();
    assert_eq!(search_first(&edit(""), &en), Decision::Allow);
}

#[test]
fn search_first_patron_igual_al_de_kb_uso_py() {
    let rs = std::fs::read_to_string(format!(
        "{}/src/hook/guards/search_first.rs",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let py = std::fs::read_to_string(format!(
        "{}/../scripts/kb-uso.py",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let literal = |s: &str, ancla: &str| -> String {
        let l = s.lines().find(|l| l.contains(ancla)).expect(ancla);
        let ini = l.find("r\"").unwrap() + 2;
        let fin = l.rfind('"').unwrap();
        l[ini..fin].to_string()
    };
    let r = literal(&rs, "r\"(^|");
    let p = literal(&py, "BUSQUEDA_PATRON = r\"");
    assert_eq!(r, p);
    assert_eq!(r, exo::hook::guards::search_first::BUSQUEDA_PATRON);
}
