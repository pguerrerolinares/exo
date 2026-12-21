# Plan: skill `secciones`

> For agentic workers: ejecución con `exo:orchestrate`.

**Goal:** skill `exo:secciones` que parte un repo en secciones con dueño exclusivo de ficheros (mapa en pathspecs de git, validado por script) y lanza una sesión de `exo:fabrica` por sección y ola.

**Architecture:** `plugins/exo/skills/secciones/` con un `SKILL.md` router (movimientos `mapa` y `lanzar`), tres reference files en prosa y un script bash determinista `scripts/secciones-check` que valida disjunción, huérfanos y el diff de una rama. `exo:fabrica` gana una sección corta que acepta «sección <ID> de <mapa>» como alcance y exige el check antes del PR.

**Tech Stack:** bash, git ≥2.43, coreutils; markdown de skills de Claude Code/Codex.

**Spec:** `docs/superpowers/specs/2026-12-21-secciones-design.md`

**Global Constraints:**
- Exit codes de `secciones-check`: 0 limpio, 1 incumplimiento, 2 no puede leer (mapa ilegible, base no resoluble, fatal de git).
- Bloques de datos: fence ` ```pathspec ` por sección y ` ```pathspec fuera ` para lo excluido a propósito; id = texto tras `### ` hasta ` — `; cabecera `Medido: <sha7> <AAAA-MM-DD>`.
- Base: `--base <ref>` o el primero que exista de `origin/HEAD`, `origin/main`, `origin/master`; ninguno ⇒ exit 2.
- Ficheros de una sección = `git diff --name-only <árbol vacío> <base> -- <pathspecs>`; nunca `ls-files` ni el índice local.
- git siempre con `-c core.quotePath=false`; comparación con `LC_ALL=C sort` y `comm`; `cd` al toplevel antes de nada.
- `--rama`: `git diff --no-renames --name-only <base>...HEAD`, resta de conjuntos contra lo mismo con las pathspecs de `<id>`; `.fabrica/` permitido.
- Rama de sección: `fabrica/simplifica-<id>-<sha7>`.
- Headless: `claude -p -w fabrica-simplifica-<id> --permission-mode auto "<prompt>"`; prompt en lenguaje natural («Usa el skill exo:fabrica para la sección <ID> de <mapa>…»), nunca slash.
- Versión nueva: `1.48.0` en `plugins/exo/.claude-plugin/plugin.json`, `plugins/exo/.codex-plugin/plugin.json` y `.claude-plugin/marketplace.json`.

## Cierre de ola

- `bash plugins/exo/scripts/test-secciones-check.sh` → verde = `0 fail`
- `bash scripts/check-skill-refs.sh` → exit 0
- `EXO_BIN="$(command -v exo)" bash scripts/check-prosa-cli.sh` → exit 0
- `bash plugins/exo/scripts/test-fabrica-contrato.sh` → exit 0
- `bash scripts/test-versiones.sh` → exit 0
- `bash scripts/test-exec-bit.sh` → exit 0
- `bash scripts/test-docs-vivos.sh` → exit 0
- `bash scripts/test-shellcheck.sh` → exit 0
- `BASE=origin/main bash scripts/plugin-bump-gate.sh` → exit 0

## Recursos compartidos

ninguno (los tests crean repos en `mktemp -d`).

## Olas

- Ola 1: T1 (`secciones-check`).
- Ola 2: T2 (prosa del skill), consume la CLI de T1.
- Ola 3: T3 (wiring: fabrica, versiones, listas); `check-skill-refs` necesita `skills/secciones/SKILL.md` de T2.
- `task-dag` da `[[1],[2],[3]]`: secuencial por los `Consumes`.

### Task 1: `secciones-check`

**Files:**
- Create: `plugins/exo/skills/secciones/scripts/secciones-check`
- Test: `plugins/exo/scripts/test-secciones-check.sh`

**Interfaces:**
- Produces: `secciones-check <mapa> [--base <ref>]` → exit 0|1|2; stdout: una línea por incumplimiento (`duplicado: <fichero> en <id1> y <id2>`, `huerfano: <fichero>`, `muerta: <id>: <pathspec>`)
- Produces: `secciones-check <mapa> --rama <id> [--base <ref>]` → exit 0|1|2; stdout `fuera: <fichero>` por fichero fuera de la sección
- Produces: errores de exit 2 en stderr con prefijo `secciones-check: `

**Tests:** (repo temporal con remoto falso `origin` que tiene `main` y no `HEAD`; patrón PASS/FAIL de los `test-*.sh` del plugin)
- `limpio`: dos secciones disjuntas que cubren el árbol → exit 0, stdout vacío. Falla si el check no sabe decir verde.
- `duplicado`: un fichero casado por dos secciones → exit 1 y `duplicado: <f> en A y B`. Falla si la disjunción no se comprueba.
- `exclude`: `src/x/` + `:(exclude)src/x/ig*` en A y `src/x/ig*` en B → exit 0. Falla si los excludes no se pasan en la misma invocación.
- `estrella_cruza`: `src/x/ig*` casa `src/x/ig_dir/c.py` (sin `:(glob)`) → ese fichero cuenta en B. Falla si se reinterpreta la semántica de git.
- `no_ascii`: `src/x/ñ.py` → exit 0 con el fichero asignado. Falla si quotePath rompe la comparación.
- `linea_muerta`: bloque con `nope/` y `src/x/` → exit 1 y `muerta: A: nope/`. Falla si una pathspec muerta pasa en silencio.
- `huerfano` / `huerfano_en_fuera`: fichero sin sección → exit 1 `huerfano: <f>`; el mismo listado en `pathspec fuera` → exit 0.
- `solo_indice_local`: fichero commiteado en local y no en `origin/main` → no aparece como huérfano. Falla si se mide el índice local.
- `ilegible`: sin bloques; bloque solo con exclude; línea con espacio final; sin `Medido:`; id duplicado → exit 2 cada uno.
- `sin_base`: remoto sin `HEAD`, `main` ni `master` y sin `--base` → exit 2.
- `rama_dentro` / `rama_fuera` / `rama_mv` / `rama_fabrica`: rama que toca solo A → 0; que toca un fichero de B → 1 `fuera: <f>`; `git mv` de un fichero de B a A → 1; que toca A y `.fabrica/notas.md` → 0. Falla si renombres o el ledger se tratan mal.

**Verificación:** `bash plugins/exo/scripts/test-secciones-check.sh` → todos PASS, `0 fail`; `git ls-files -s plugins/exo/skills/secciones/scripts/secciones-check` → modo `100755`

**Review Focus:**
- Pathspecs con espacios internos legítimos (rutas con espacio): se pasan como un argumento por línea, sin word-splitting (test `no_ascii` + revisar el array).
- `cd` al toplevel cuando se invoca desde un subdirectorio con mapa relativo: el mapa se resuelve antes del `cd` (test desde subdir dentro de `limpio`).
- Fatal de git (sin merge-base en `--rama`) → exit 2, nunca 1 ni 0 (test `rama_fuera` con base inexistente).
- Bloque ` ```pathspec fuera ` no cuenta como sección para duplicados.

### Task 2: skill `secciones` (prosa)

**Files:**
- Create: `plugins/exo/skills/secciones/SKILL.md`
- Create: `plugins/exo/skills/secciones/mapa.md`
- Create: `plugins/exo/skills/secciones/plantilla.md`
- Create: `plugins/exo/skills/secciones/lanzar.md`

**Interfaces:**
- Consumes: `secciones-check <mapa> [--base <ref>]` @Task 1
- Consumes: `secciones-check <mapa> --rama <id> [--base <ref>]` @Task 1
- Produces: skill `exo:secciones` (frontmatter `name: secciones`, `description` de disparo: partir un repo para fábricas en paralelo o lanzar la ola siguiente de un mapa)

**Tests:** ninguno

**Verificación:** `bash scripts/check-skill-refs.sh` → exit 0; `EXO_BIN="$(command -v exo)" bash scripts/check-prosa-cli.sh` → exit 0; el ejemplo de `plantilla.md` copiado a un repo de juguete pasa `secciones-check` (lo hace el reviewer a mano)

**Review Focus:** (desprotegidos por decisión: prosa sin test; el reviewer los comprueba contra la spec)
- `mapa.md` cubre los 9 pasos de la spec § Movimiento `mapa`, incluido medir sobre `origin` y commitear el mapa en PR antes de lanzar.
- `lanzar.md`: re-entrante por `gh pr list --state all --head fabrica/simplifica-<id>-<sha7>`; ola 2 bloqueada mientras quede PR de ola 1 sin mergear; primera pasada = piloto de 2 secciones sin recursos compartidos; orden de host `start_session` → `claude -p -w … --permission-mode auto` → `codex exec -C <wt> -s workspace-write` → imprimir prompts; lista worktrees `locked` sin borrarlos.
- `plantilla.md` documenta la semántica de `*` sin `:(glob)`, el bloque `fuera`, `Medido:`, reglas de frontera y el criterio de mejora con su fuente.
- Cita de `P` (directorio base del skill) para invocar el script, como hace `campana.md`, nunca una ruta de la caché sacada de `ls`.

### Task 3: wiring en fabrica, versión y listas

**Files:**
- Modify: `plugins/exo/skills/fabrica/SKILL.md`
- Modify: `plugins/exo/.claude-plugin/plugin.json`
- Modify: `plugins/exo/.codex-plugin/plugin.json`
- Modify: `.claude-plugin/marketplace.json`
- Modify: `plugins/exo/README.md`
- Modify: `README.md`
- Modify: `docs/arquitectura.md`

**Interfaces:**
- Consumes: skill `exo:secciones` @Task 2
- Consumes: `secciones-check <mapa> --rama <id> [--base <ref>]` @Task 1

**Tests:** ninguno

**Verificación:** `bash plugins/exo/scripts/test-fabrica-contrato.sh && bash scripts/test-versiones.sh && BASE=origin/main bash scripts/plugin-bump-gate.sh && bash scripts/check-skill-refs.sh && bash scripts/test-docs-vivos.sh` → exit 0 (antes del cambio `plugin-bump-gate` falla si T1/T2 ya tocaron `plugins/exo/`)

**Review Focus:**
- La sección nueva de `fabrica/SKILL.md` no altera los seis encabezados que exige `test-fabrica-contrato.sh` y dice: alcance = pathspecs, terreno código existente, rama `fabrica/simplifica-<id>-<sha7>` (renombrar con `git branch -m` si nació como `worktree-<n>`), `secciones-check <mapa> --rama <id>` en 0 antes del PR.
- `1.48.0` idéntico en los tres manifiestos y «diez skills» con `secciones` en las tres descripciones.
- Tabla de `plugins/exo/README.md` con fila `secciones` y título «Skills (10)»; `README.md` raíz y `docs/arquitectura.md` §4.4 listan `secciones`.
