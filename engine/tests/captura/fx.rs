//! Fixture compartido de `captura.rs` y `captura_cli.rs`: estado, KB y repo en un tempdir,
//! sin tocar el entorno del proceso (la KB entra por `seams`, no por `EXO_KB`).
#![allow(dead_code)]

use exo::captura::Borrador;
use exo::config::Captura;
use exo::hook::evento::{Entorno, Evento, EventoKind, Harness, Tool, clasifica};
use exo::hook::journal;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Fx {
    pub dir: tempfile::TempDir,
    pub en: Entorno,
    pub kb: PathBuf,
    pub repo: PathBuf,
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn repo_git(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "ana@example.com"]);
    git(dir, &["config", "user.name", "Ana"]);
    // Fechado en el pasado: el `--since` de la entrada no debe verlo.
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["commit", "-q", "--allow-empty", "-m", "inicio"])
        .env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z")
        .output()
        .unwrap();
    assert!(o.status.success());
}

pub fn entorno(state: &Path, kb: Option<&Path>, ociosa_s: u64, activa: Option<bool>) -> Entorno {
    let mut seams = exo::state::Seams::resuelve(|_| None);
    seams.exo_kb = kb.map(Path::to_path_buf);
    seams.exo_kb_name = Some("kbprueba".into());
    seams.captura = Some(Captura {
        activa,
        ociosa_s: Some(ociosa_s),
        ..Default::default()
    });
    Entorno {
        state_dir: state.to_path_buf(),
        reflex_log: state.join("reflex.jsonl"),
        rutas: exo::state::Rutas::resuelve(Path::new("."), |_| None),
        seams,
        cdpath_definido: false,
        panic_guard: None,
    }
}

impl Fx {
    pub fn nuevo(ociosa_s: u64) -> Fx {
        let dir = tempfile::tempdir().unwrap();
        let kb = dir.path().join("kb");
        let repo = dir.path().join("repo");
        repo_git(&kb);
        repo_git(&repo);
        let en = entorno(&dir.path().join("state"), Some(&kb), ociosa_s, None);
        Fx { dir, en, kb, repo }
    }

    pub fn evento(
        &self,
        kind: EventoKind,
        sid: &str,
        tool: Option<(&str, serde_json::Value)>,
        crudo: &str,
    ) -> Evento {
        let tool = tool.map(|(nombre, input)| {
            let (clase, command, paths) = clasifica(nombre, &input);
            Tool {
                nombre: nombre.into(),
                clase,
                input,
                command,
                paths,
            }
        });
        Evento {
            harness: Harness::Claude,
            kind,
            session_id: sid.into(),
            cwd: self.repo.display().to_string(),
            agent_id: String::new(),
            agent_type: String::new(),
            source: String::new(),
            prompt: String::new(),
            crudo: crudo.into(),
            tool,
        }
    }

    /// Un `Edit` con éxito sobre `<repo>/<rel>`, como lo deja el hook en el journal.
    pub fn edita(&self, sid: &str, rel: &str, ok: Option<bool>) {
        let f = self.repo.join(rel).display().to_string();
        let ev = self.evento(
            EventoKind::PostToolUse,
            sid,
            Some(("Edit", json!({"file_path": f}))),
            "",
        );
        journal::registra_tool(&self.en, &ev, ok).unwrap();
    }

    pub fn bash(&self, sid: &str) {
        let ev = self.evento(
            EventoKind::PostToolUse,
            sid,
            Some(("Bash", json!({"command": "ls"}))),
            "",
        );
        journal::registra_tool(&self.en, &ev, Some(true)).unwrap();
    }

    pub fn marca(&self, sid: &str, code: &str) {
        let ev = self.evento(EventoKind::PostToolUse, sid, None, "");
        journal::registra_marca(&self.en, &ev, code).unwrap();
    }

    pub fn stop(&self, sid: &str, mensaje: &str) {
        self.stop_con(&self.en, sid, mensaje);
    }

    pub fn stop_con(&self, en: &Entorno, sid: &str, mensaje: &str) {
        let crudo = json!({"session_id": sid, "last_assistant_message": mensaje}).to_string();
        let ev = self.evento(EventoKind::Stop, sid, None, &crudo);
        exo::captura::anota_borrador(en, &ev).unwrap();
    }

    pub fn cierra(&self, sid: &str) {
        exo::captura::cierra_borrador(&self.en, Harness::Claude, sid).unwrap();
    }

    /// Sesión de un turno con una edición y cierre.
    pub fn sesion_cerrada(&self, sid: &str, mensaje: &str) {
        self.edita(sid, "src/a.txt", Some(true));
        self.stop(sid, mensaje);
        self.cierra(sid);
    }

    pub fn pendiente(&self, sid: &str) -> PathBuf {
        self.en
            .state_dir
            .join(format!("captura/pendientes/claude-{sid}.json"))
    }

    pub fn borrador(&self, sid: &str) -> Borrador {
        serde_json::from_slice(&std::fs::read(self.pendiente(sid)).unwrap()).unwrap()
    }

    pub fn reescribe_borrador(&self, sid: &str, f: impl FnOnce(&mut serde_json::Value)) {
        let mut v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(self.pendiente(sid)).unwrap()).unwrap();
        f(&mut v);
        std::fs::write(self.pendiente(sid), serde_json::to_vec(&v).unwrap()).unwrap();
    }

    pub fn bandeja(&self) -> String {
        std::fs::read_to_string(self.kb.join("log/sesiones-ana.md")).unwrap_or_default()
    }

    pub fn libro(&self) -> Vec<serde_json::Value> {
        std::fs::read_to_string(self.en.state_dir.join("memoria-log.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

pub fn ahora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

impl Fx {
    /// Un `Bash` cuyo cwd es `cwd` (por defecto la sesión trabaja en `repo`).
    pub fn bash_en(&self, sid: &str, cwd: &Path) {
        let mut ev = self.evento(
            EventoKind::PostToolUse,
            sid,
            Some(("Bash", json!({"command": "git commit -q -m x"}))),
            "",
        );
        ev.cwd = cwd.display().to_string();
        journal::registra_tool(&self.en, &ev, Some(true)).unwrap();
    }

    /// Un `Bash` con éxito y ese comando, desde el cwd de la sesión (`repo`).
    pub fn shell(&self, sid: &str, cmd: &str) {
        let ev = self.evento(
            EventoKind::PostToolUse,
            sid,
            Some(("Bash", json!({"command": cmd}))),
            "",
        );
        journal::registra_tool(&self.en, &ev, Some(true)).unwrap();
    }

    /// Otro repo del mismo autor, hermano de `repo`.
    pub fn otro_repo(&self, nombre: &str) -> PathBuf {
        let d = self.dir.path().join(nombre);
        repo_git(&d);
        d
    }

    /// `Stop` con el cwd en `cwd`: el borrador hereda ese cwd.
    pub fn stop_en(&self, sid: &str, mensaje: &str, cwd: &Path) {
        let crudo = json!({"session_id": sid, "last_assistant_message": mensaje}).to_string();
        let mut ev = self.evento(EventoKind::Stop, sid, None, &crudo);
        ev.cwd = cwd.display().to_string();
        exo::captura::anota_borrador(&self.en, &ev).unwrap();
    }
}

/// Commit con fichero nuevo en `dir`; `email` distinto del configurado lo firma otro autor.
pub fn commit_en(dir: &Path, fichero: &str, asunto: &str, email: Option<&str>) {
    std::fs::write(dir.join(fichero), asunto).unwrap();
    git(dir, &["add", fichero]);
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(["commit", "-q", "-m", asunto]);
    if let Some(e) = email {
        c.env("GIT_AUTHOR_EMAIL", e).env("GIT_COMMITTER_EMAIL", e);
    }
    assert!(c.status().unwrap().success());
}
