# exo

Memoria persistente para agentes de código. exo guarda lo que decides y
aprendes en una KB de notas markdown versionada con git, la indexa en local
(texto completo + embeddings, SQLite en un solo fichero) y se la devuelve al
agente cuando la necesita: al empezar la sesión y cuando busca.

**Para quién es hoy:** exo es el sistema de trabajo de su autor, publicado tal
cual (MIT). Funciona y se prueba en Linux y Windows, pero lo decide un
solo usuario: sin promesa de estabilidad ni soporte.

**En diapositivas:** [qué es exo y cómo funciona cada skill](https://claude.ai/artifact/33HZ1MjKXJu7b19mow4JMv).

## Qué problema resuelve

Un agente como Claude Code empieza cada sesión sin memoria: las decisiones de
ayer, los errores ya diagnosticados y las convenciones del proyecto hay que
volver a contárselas. exo lo resuelve con tres piezas que se usan por
separado:

- **La KB** — notas markdown con frontmatter (`tier: core | stable | log`), en
  tu disco y en git. Se leen sin exo.
- **El engine** — `exo`, un binario sin runtime: indexa la KB y sirve búsqueda
  y recall (`exo --help`).
- **El plugin de Claude Code** — `plugins/exo/`: hooks que inyectan el recall
  al arrancar y las reglas duras del repo en cada prompt, skills de proceso
  (plan, tdd, debug, document…; solo `document` y `distill` escriben en la KB)
  y los agentes `executor` y `consultor`.

## Instalar

**Con un agente (recomendado):** pide a Claude Code *«clona `<url de este
repo>` y sigue su `docs/instalar-con-agente.md`»*. La guía es un runbook para el agente: qué
preguntarte, binario, KB, plugin, reinicio y verificación. Después,
[`docs/sembrar-kb.md`](docs/sembrar-kb.md) llena la KB nueva con tus
proyectos activos.

A mano:

```bash
curl -fsSL https://raw.githubusercontent.com/pguerrerolinares/exo/main/install.sh | bash
```

Requisitos: `git` y `jq`; `curl` y `sha256sum` (o `shasum`) para `install.sh`;
`python3` para el reflejo `delegar-decision` (sin él se abstiene en silencio).
`jq` y bash los siguen necesitando los hooks que quedan como `.sh`; los guards
que ya viven en `exo hook` no. El plugin 1.37.1 exige un engine ≥ 0.19.0. Ni
Rust ni toolchain C. Detalle y camino desde
fuente: [`docs/instalacion.md`](docs/instalacion.md).

## Ejemplo de extremo a extremo

```bash
# 1. KB nueva desde la plantilla, versionada con git e indexada.
#    La primera vez descarga el modelo de embeddings (~0,6 GB).
exo init --kb ~/mi-kb --name mi-kb

# 2. Una decisión, como nota.
cat > nota.md <<'EOF'
---
tags: [sqlite, decision]
---
Usamos SQLite con FTS5: el índice cabe en un fichero y no hay servidor que mantener.
EOF
exo write new --dir learnings --title "Por qué SQLite" --tier stable --from nota.md

# 3. `write` no indexa: lo hace `exo index` (con el plugin, lo refrescan sus hooks).
exo index

# 4. Recupérala. Default hybrid: carga el modelo de embeddings; `--type fts` es el modo léxico barato.
exo search "servidor que mantener"
exo recall --query "qué base de datos usamos" --limit 3
```

`exo search` devuelve `mi-kb/learnings/por-que-sqlite` como primer resultado,
y `exo recall --query` la sirve primera con su score y el fragmento que casa
con la consulta: una lista corta para que el agente decida qué nota abre.

## Arquitectura

```mermaid
flowchart TB
    subgraph host["Claude Code (host)"]
        direction TB
        skills["skills/<br/>exo:brainstorm · factory · plan · orchestrate · tdd<br/>debug · verify · document · distill · sections · coordinate · audit · draft · close"]
        agent["agents/<br/>exo:executor · exo:consultor"]
        hooks["hooks/ + mod register.ts<br/>SessionStart · SubagentStart · SubagentStop<br/>Stop · PreToolUse · prompt.submit/compose"]
    end

    subgraph bin["exo — binario Rust, sin runtime"]
        direction TB
        c1["init · config · doctor"]
        c2["index · rebuild · search · recall · write"]
        c3["targets · budget · lint · ratchet · rules · rotate · stale"]
    end

    cfg[("~/.exo/config.toml")]
    db[("~/.exo/index.db<br/>SQLite: FTS5 + sqlite-vec")]
    kb[("KB markdown + git<br/>core/ learnings/ projects/<br/>log/ archive/log/")]
    tpl["kb-template/<br/>embebido en el binario"]
    pc["pre-commit de la KB"]

    host -->|"CLI, envelope JSON v2"| bin
    pc -->|"budget · ratchet --staged · rules --check"| bin
    bin -->|lee| cfg
    bin -->|lee/escribe| db
    bin -->|lee/escribe| kb
    tpl -.->|"exo init"| kb
    tpl -.->|"exo init"| cfg
```

## Idioma

exo es un producto **en español**: el default de embeddings es
`jina-embeddings-v2-base-es` y la línea base del eval de retrieval está medida
en español. El modelo es configurable (`[embeddings] model` en
`~/.exo/config.toml`), pero **multiidioma es un frente futuro, no una
promesa**: nadie ha medido el retrieval de exo en otra lengua.

## Capa thin: el plugin `exo`

`plugins/exo/` reúne catorce skills de proceso (brainstorm · factory · plan · orchestrate ·
tdd · debug · verify · document · distill · sections · coordinate · audit · draft · close), dos agentes (`exo:executor`, que
implementa tareas acotadas, y `exo:consultor`, de solo lectura, para decisiones
de diseño) y una capa de reflejos: trece hooks (ocho scripts de shell y cinco
cableados de `exo hook`, el comando del engine) más un mod
(`hooks/register.ts`) que entregan en el punto de acción el conocimiento
procedural y las **reglas duras** (las del dueño, de `core/reglas-duras.md`, y
las del repo, de su nota de proyecto; `exo rules` las resuelve y su `--check`
las gatea en el pre-commit de la KB). Los reflejos se abstienen por defecto y
solo bloquean en cuatro hooks, con tope y escape. La tabla de hooks, el canal
de reglas y la atribución viven en
[`plugins/exo/README.md`](plugins/exo/README.md).

Los guards de Bash y search-first, el recall de arranque (`SessionStart`) y el
reindexado (`Stop`) son ya código del engine: `exo hook claude <evento>`
(siempre sale con 0, anota un journal por sesión en `~/.exo/state/`). Claude Code y Codex están soportados con el mismo comando
(`exo hook codex <evento>`); pi es un subproyecto pendiente, sin fecha (ver
`docs/arquitectura.md` §4.3).

### Codex

```bash
exo setup codex   # lo corre install.sh si hay codex en el PATH: roles y bloque en config.toml
codex plugin marketplace add pguerrerolinares/exo --sparse plugins/exo --sparse .claude-plugin
codex plugin add exo@exo
```

Después, acepta la confianza de los hooks en el primer uso. Los hooks heredan
el `PATH` de la sesión de Codex: si lo lanzas desde un IDE, `exo` tiene que
estar en él. Qué guards cubre en Codex (matriz resumida en
`docs/arquitectura.md` §4.3.1) y el detalle de la instalación, en
`docs/instalacion.md` §5.1. Verify queda en solo log; no hay detección de
superpowers ni testigo `ss-<sid>`.

Este repo es la **fuente de verdad** del plugin (co-evoluciona con el engine y
con sus evals de paridad en `evals/prep-m3/`) y su propio marketplace:
`.claude-plugin/marketplace.json` sirve `plugins/exo/`. Id de plugin: `exo@exo`.

## Documentación

- Cómo funciona, derivado del código: [`docs/arquitectura.md`](docs/arquitectura.md)
- Instalación guiada por un agente: [`docs/instalar-con-agente.md`](docs/instalar-con-agente.md) y [`docs/sembrar-kb.md`](docs/sembrar-kb.md)
- Instalación, compilar desde fuente y tests: [`docs/instalacion.md`](docs/instalacion.md)
- **Qué falta y qué está roto: [`docs/backlog.md`](docs/backlog.md)** — léelo
  antes de asumir que algo está terminado.
- Historial de diseño (specs, planes, verdicts, consultorías):
  `docs/superpowers/` y `evals/`. Son instantáneas fechadas, no documentación
  viva.

## Atribución

`exo` destila el catálogo de [`obra/superpowers`](https://github.com/obra/superpowers)
— **MIT, © 2025 Jesse Vincent** — más doctrina propia. La copia literal de la licencia
está en `plugins/exo/LICENSES/superpowers.LICENSE`, y el reparto skill a skill
(qué absorbe de superpowers y qué es fuente propia) en `plugins/exo/README.md`.

El engine **no** contiene ni vendoriza código de basic-memory (AGPL-3.0-or-later):
el diseño se estudió, el código no se copió. Veto explícito en la spec madre.
