//! Matriz guard x harness: qué garantiza cada guard en cada harness.

use super::evento::{EventoKind, Harness};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    GitC,
    ZeroResiduo,
    Verify,
    SearchFirst,
    Index,
    RecallContrato,
    RecallCompact,
    RecallSuperpowers,
    RecallGatePendiente,
    ReglasTestigo,
    ReglasInyecta,
    MarcaCompact,
    Compromiso,
    Captura,
    CapturaCierre,
    CapturaArranque,
    MarcaKb,
    EstadoCompartido,
    Secretos,
    ReglaCuando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Soporte {
    /// Observado: el golden del harness trae el evento (lo exige `hook_matriz`).
    Soportado,
    Degradado(&'static str),
    /// El harness documenta el evento y el guard está cableado y actúa, pero el golden
    /// congelado no lo trae. No se inventa la línea en el golden ni se desconecta el guard:
    /// se dice aquí. Al recapturar el golden con el evento, pasa a `Soportado`.
    Documentado(&'static str),
    NoSoportado(&'static str),
}

pub const GUARDS: [Guard; 20] = [
    Guard::GitC,
    Guard::ZeroResiduo,
    Guard::Verify,
    Guard::SearchFirst,
    Guard::Index,
    Guard::RecallContrato,
    Guard::RecallCompact,
    Guard::RecallSuperpowers,
    Guard::RecallGatePendiente,
    Guard::ReglasTestigo,
    Guard::ReglasInyecta,
    Guard::MarcaCompact,
    Guard::Compromiso,
    Guard::Captura,
    Guard::CapturaCierre,
    Guard::CapturaArranque,
    Guard::MarcaKb,
    Guard::EstadoCompartido,
    Guard::Secretos,
    Guard::ReglaCuando,
];

impl Guard {
    /// También es el valor de `EXO_HOOK_PANIC` y el payload de `hook-panic`.
    pub fn nombre(&self) -> &'static str {
        match self {
            Guard::GitC => "git-c",
            Guard::ZeroResiduo => "zero-residuo",
            Guard::Verify => "verify",
            Guard::SearchFirst => "search-first",
            Guard::Index => "index",
            Guard::RecallContrato => "recall-contrato",
            Guard::RecallCompact => "recall-compact",
            Guard::RecallSuperpowers => "recall-superpowers",
            Guard::RecallGatePendiente => "recall-gate-pendiente",
            Guard::ReglasTestigo => "reglas-testigo",
            Guard::ReglasInyecta => "reglas-inyecta",
            Guard::MarcaCompact => "marca-compact",
            Guard::Compromiso => "compromiso",
            Guard::Captura => "captura",
            Guard::CapturaCierre => "captura-cierre",
            Guard::CapturaArranque => "captura-arranque",
            Guard::MarcaKb => "marca-kb",
            Guard::EstadoCompartido => "estado-compartido",
            Guard::Secretos => "secretos",
            Guard::ReglaCuando => "regla-cuando",
        }
    }

    pub fn evento(&self) -> EventoKind {
        match self {
            Guard::GitC
            | Guard::ZeroResiduo
            | Guard::Verify
            | Guard::SearchFirst
            | Guard::EstadoCompartido
            | Guard::Secretos
            | Guard::ReglaCuando => EventoKind::PreToolUse,
            Guard::Index | Guard::Captura => EventoKind::Stop,
            Guard::CapturaCierre => EventoKind::SessionEnd,
            Guard::MarcaKb => EventoKind::PostToolUse,
            Guard::RecallContrato
            | Guard::RecallCompact
            | Guard::RecallSuperpowers
            | Guard::RecallGatePendiente
            | Guard::ReglasTestigo
            | Guard::ReglasInyecta
            | Guard::CapturaArranque => EventoKind::SessionStart,
            Guard::MarcaCompact => EventoKind::PostCompact,
            Guard::Compromiso => EventoKind::UserPromptSubmit,
        }
    }

    /// Campos que el payload tiene que traer para que el guard actúe.
    pub fn requiere(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            Guard::RecallCompact => &[("source", "compact")],
            _ => &[],
        }
    }

    /// Tools que el guard necesita ver; la config de hooks del harness debe cubrirlas.
    /// Los guards que no actúan sobre una tool devuelven vacío.
    pub fn tools(&self, h: Harness) -> &'static [&'static str] {
        match (self, h) {
            (
                Guard::GitC | Guard::ZeroResiduo | Guard::Verify | Guard::EstadoCompartido,
                Harness::Claude,
            ) => &["Bash", "PowerShell"],
            (
                Guard::GitC | Guard::ZeroResiduo | Guard::Verify | Guard::EstadoCompartido,
                Harness::Codex,
            ) => &["Bash"],
            (Guard::Secretos, Harness::Claude) => {
                &["Bash", "PowerShell", "Edit", "Write", "NotebookEdit"]
            }
            (Guard::Secretos, Harness::Codex) => &["Bash", "apply_patch"],
            (Guard::SearchFirst, Harness::Claude) => {
                &["Agent", "Task", "Edit", "Write", "NotebookEdit"]
            }
            // `collaborationspawn_agent` en 0.166.0, `spawn_agent` en HEAD.
            (Guard::SearchFirst, Harness::Codex) => {
                &["apply_patch", "spawn_agent", "collaborationspawn_agent"]
            }
            (Guard::ReglaCuando, Harness::Claude) => &[
                "Bash",
                "PowerShell",
                "Agent",
                "Task",
                "Edit",
                "Write",
                "NotebookEdit",
            ],
            (Guard::ReglaCuando, Harness::Codex) => &[
                "Bash",
                "apply_patch",
                "spawn_agent",
                "collaborationspawn_agent",
            ],
            (Guard::MarcaKb, Harness::Claude) => {
                &["Bash", "PowerShell", "Edit", "Write", "NotebookEdit"]
            }
            (Guard::MarcaKb, Harness::Codex) => &["Bash", "apply_patch"],
            (
                Guard::Index
                | Guard::Captura
                | Guard::CapturaCierre
                | Guard::CapturaArranque
                | Guard::RecallContrato
                | Guard::RecallCompact
                | Guard::RecallSuperpowers
                | Guard::RecallGatePendiente
                | Guard::ReglasTestigo
                | Guard::ReglasInyecta
                | Guard::MarcaCompact
                | Guard::Compromiso,
                _,
            ) => &[],
        }
    }

    /// Variantes de `Decision` que el guard puede devolver.
    pub fn decisiones(&self) -> &'static [&'static str] {
        match self {
            Guard::GitC => &["Rewrite", "Allow"],
            Guard::ZeroResiduo | Guard::Secretos => &["Deny", "Allow"],
            Guard::EstadoCompartido => &["Ask", "Allow"],
            Guard::Verify => &["Allow"],
            Guard::SearchFirst | Guard::ReglaCuando => &["Deny", "Steer", "Allow"],
            Guard::Compromiso => &["Steer", "Allow"],
            Guard::Index
            | Guard::RecallContrato
            | Guard::RecallCompact
            | Guard::MarcaCompact
            | Guard::Captura
            | Guard::CapturaCierre
            | Guard::CapturaArranque
            | Guard::MarcaKb => &["Allow"],
            Guard::RecallSuperpowers
            | Guard::RecallGatePendiente
            | Guard::ReglasTestigo
            | Guard::ReglasInyecta => &["Avisa"],
        }
    }
}

pub fn soporte(g: Guard, h: Harness) -> Soporte {
    match (g, h) {
        (Guard::GitC, Harness::Claude) => Soporte::Soportado,
        (Guard::ZeroResiduo, Harness::Claude) => Soporte::Soportado,
        (Guard::Verify, Harness::Claude) => Soporte::Soportado,
        (Guard::SearchFirst, Harness::Claude) => Soporte::Soportado,
        (Guard::GitC, Harness::Codex) => Soporte::Soportado,
        (Guard::ZeroResiduo, Harness::Codex) => Soporte::Soportado,
        (Guard::Verify, Harness::Codex) => Soporte::Degradado("ok: null, solo log"),
        (Guard::SearchFirst, Harness::Codex) => Soporte::Soportado,
        (Guard::Index, Harness::Claude) => Soporte::Soportado,
        (Guard::Index, Harness::Codex) => Soporte::Soportado,
        (Guard::RecallContrato, Harness::Claude) => Soporte::Soportado,
        (Guard::RecallContrato, Harness::Codex) => Soporte::Soportado,
        (Guard::RecallCompact, Harness::Claude) => Soporte::Soportado,
        // La spec §6.2 lo daba NoSoportado; el golden recapturado de 0.166.0 trae SessionStart
        // con source=compact (condición §8.6), así que la reafirmación también llega por ahí.
        (Guard::RecallCompact, Harness::Codex) => Soporte::Soportado,
        (Guard::RecallSuperpowers, Harness::Claude) => Soporte::Soportado,
        (Guard::RecallSuperpowers, Harness::Codex) => {
            Soporte::NoSoportado("lee ~/.claude/settings.json")
        }
        (Guard::RecallGatePendiente, Harness::Claude) => Soporte::Soportado,
        (Guard::RecallGatePendiente, Harness::Codex) => Soporte::Soportado,
        (Guard::ReglasTestigo, Harness::Claude) => Soporte::Soportado,
        (Guard::ReglasTestigo, Harness::Codex) => Soporte::NoSoportado("nadie lee ss-<sid>"),
        (Guard::ReglasInyecta, Harness::Claude) => Soporte::NoSoportado("lo hace el mod"),
        (Guard::ReglasInyecta, Harness::Codex) => Soporte::Soportado,
        (Guard::MarcaCompact, Harness::Claude) => Soporte::NoSoportado("no hace falta"),
        (Guard::MarcaCompact, Harness::Codex) => Soporte::Soportado,
        // Codex trae UserPromptSubmit con additionalContext (golden 0.166.0 y codex.json).
        (Guard::Compromiso, _) => Soporte::Soportado,
        (Guard::Captura | Guard::CapturaArranque | Guard::MarcaKb, _) => Soporte::Soportado,
        // Soportado exige un SessionEnd observado en el golden y el de 2.1.317 no lo trae
        // (`scripts/smoke-claude.sh` no lo capturaba). El evento está en la doc de hooks de
        // Claude Code; si no llegara, el borrador lo promueve igualmente la ociosidad.
        (Guard::CapturaCierre, Harness::Claude) => Soporte::Documentado(
            "SessionEnd documentado, sin observar en el golden 2.1.317: si no llega, promueve la ociosidad",
        ),
        (Guard::EstadoCompartido, Harness::Claude) => Soporte::Soportado,
        // Codex rechaza `permissionDecision: ask`: el adapter lo baja a `additionalContext`.
        (Guard::EstadoCompartido, Harness::Codex) => {
            Soporte::Degradado("sin ask en Codex: aviso al modelo, no confirmación")
        }
        (Guard::Secretos, _) => Soporte::Soportado,
        (Guard::ReglaCuando, _) => Soporte::Soportado,
        (Guard::CapturaCierre, Harness::Codex) => {
            Soporte::NoSoportado("no emite SessionEnd: promueve el barrendero por ociosidad")
        }
    }
}
