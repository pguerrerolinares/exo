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
- Versión nueva: `1.48.0` (la sube T1, para que `plugin-bump-gate` cierre verde desde la Ola 1) en `plugins/exo/.claude-plugin/plugin.json`, `plugins/exo/.codex-plugin/plugin.json` y `.claude-plugin/marketplace.json`.

## Cierre de ola

- `bash plugins/exo/scripts/test-secciones-check.sh` → verde = `0 fail`
- `bash scripts/check-skill-refs.sh` → exit 0
- `EXO_BIN="$(command -v exo)" bash scripts/check-prosa-cli.sh` → exit 0
- `bash plugins/exo/scripts/test-fabrica-contrato.sh` → exit 0
- `bash scripts/test-versiones.sh` → exit 0
- `bash scripts/test-exec-bit.sh` → exit 0
- `bash scripts/test-docs-vivos.sh` → exit 0
- `bash scripts/test-shellcheck.sh` → exit 0
- `BASE=origin/main bash scripts/plugin-bump-gate.sh` → exit 0 (haz `git fetch` antes del cierre de la última ola)
- `bash scripts/test-rutas-personales.sh` → exit 0
- `bash scripts/test-docs-sin-local.sh` → exit 0

## Recursos compartidos

ninguno (los tests crean repos en `mktemp -d`).

## Olas

- Ola 1: T1 (`secciones-check`).
- Ola 2: T2 (prosa del skill), consume la CLI de T1.
- Ola 3: T3 (wiring: fabrica, descripciones, listas); la sección de fabrica cita `exo:secciones`, que `check-skill-refs` resuelve contra T2.
- `task-dag` da `[[1],[2],[3]]`: secuencial por los `Consumes`.

### Task 1: `secciones-check`

**Files:**
- Create: `plugins/exo/skills/secciones/scripts/secciones-check`
- Test: `plugins/exo/scripts/test-secciones-check.sh`
- Modify: `plugins/exo/.claude-plugin/plugin.json`
- Modify: `plugins/exo/.codex-plugin/plugin.json`
- Modify: `.claude-plugin/marketplace.json`

**Interfaces:**
- Produces: `secciones-check <mapa> [--base <ref>]` → exit 0|1|2; stdout: una línea por incumplimiento (`duplicado: <fichero> en <id1> y <id2>`, `huerfano: <fichero>`, `muerta: <id>: <pathspec>`)
- Produces: `secciones-check <mapa> --rama <id> [--base <ref>]` → exit 0|1|2; stdout `fuera: <fichero>` por fichero fuera de la sección
- Produces: errores de exit 2 en stderr con prefijo `secciones-check: `; `--rama` con un id que no está en el mapa ⇒ exit 2; un fichero en una sección y también en `fuera` ⇒ exit 1 (`duplicado: <f> en <id> y fuera`)

**Tests:** (repo temporal con `git init -b main` e identidad por `-c user.name=… -c user.email=…` como `test-kb-precommit.sh`; remoto falso `origin` con `main` y sin `HEAD`; patrón PASS/FAIL de los `test-*.sh` del plugin)
- `limpio`: dos secciones disjuntas que cubren el árbol → exit 0, stdout vacío. Falla si el check no sabe decir verde.
- `duplicado`: un fichero casado por dos secciones → exit 1 y `duplicado: <f> en A y B`. Falla si la disjunción no se comprueba.
- `exclude`: `src/x/` + `:(exclude)src/x/ig*` en A y `src/x/ig*` en B → exit 0. Falla si los excludes no se pasan en la misma invocación.
- `estrella_cruza`: A = `src/x/a.py`, B = `src/x/ig*`, existe `src/x/ig_dir/c.py` → exit 0 (con `:(glob)` sería huérfano). Falla si se reinterpreta la semántica de git.
- `no_ascii_y_espacio`: `src/x/ñ.py` y `src/x/con espacio.py` sin sección → exit 1 con las líneas literales `huerfano: src/x/ñ.py` y `huerfano: src/x/con espacio.py`; en `--rama`, `fuera: src/x/ñ.py`. Falla si falta `core.quotePath=false` (saldría entrecomillado) o hay word-splitting.
- `base_master`: remoto solo con `master` → exit 0 sin `--base`. Falla si el fallback no llega a `origin/master` (bizkaia-now).
- `solo_en_origin`: fichero en `origin/main` y no en local → `huerfano: <f>`. Falla si se mide el índice local (el caso de los 150 commits).
- `en_seccion_y_fuera`: fichero en A y en `pathspec fuera` → exit 1 `duplicado: <f> en A y fuera`.
- `linea_muerta`: bloque con `nope/` y `src/x/` → exit 1, la línea exacta `muerta: A: nope/` y ninguna `muerta:` para `src/x/`. Falla si una pathspec muerta pasa en silencio.
- `huerfano` / `huerfano_en_fuera`: fichero sin sección → exit 1 `huerfano: <f>`; el mismo listado en `pathspec fuera` → exit 0.
- `solo_indice_local`: fichero commiteado en local y no en `origin/main`, que ninguna sección cubre → exit 0 y stdout vacío. Falla si se mide el índice local.
- `base_explicita`: `--base <sha>` de un commit donde falta un fichero que `origin/main` sí tiene → ese fichero no sale como huérfano. Falla si se ignora `--base`.
- `ilegible`: sin bloques; bloque solo con exclude; línea con espacio final; línea con CR final; sin `Medido:`; id duplicado → exit 2 cada uno, con stderr que empieza por `secciones-check: ` y el resto del mapa válido (un defecto por caso).
- `espacio_interno`: pathspec `src/x/con espacio.py` en una sección → exit 0, sin huérfano. Falla si se rechaza toda línea con espacio en vez de solo el espacio final.
- `sin_base`: remoto sin `HEAD`, `main` ni `master` y sin `--base` → exit 2.
- `rama_sin_merge_base`: rama huérfana con un commit propio → exit 2. Falla si el fatal de git se traga en un pipe (0 líneas = verde falso).
- `rama_id_desconocido`: `--rama Z` con Z fuera del mapa → exit 2. Falla si un `--` sin pathspecs deja la resta vacía y sale 0.
- `rama_dentro`: rama que toca solo A, y `origin/main` avanza después con un commit sobre un fichero de B → 0. Falla si se usa `base..HEAD` en vez de `base...HEAD`.
- `rama_fuera` / `rama_mv`: rama que toca un fichero de B → 1 `fuera: <f>`; `git mv` puro (contenido idéntico) de un fichero de B a A → 1. Falla si no se usa `--no-renames`.
- `rama_fabrica`: toca A y `.fabrica/notas.md` → 0; toca `.github/x.yml` o `src/.fabrica/x` → 1 con `fuera:`. Falla si se permite más que `.fabrica/` en la raíz.
- `rama_sin_commitear`: cambio sin commitear en un fichero de B → 0. Fija que lo no commiteado no cuenta.

**Verificación:** `bash plugins/exo/scripts/test-secciones-check.sh` → todos PASS, `0 fail`; `git ls-files -s plugins/exo/skills/secciones/scripts/secciones-check` → modo `100755` (también `plugins/exo/scripts/test-secciones-check.sh`: `test-plugin.sh` lo invoca como `./$t`); `bash scripts/test-versiones.sh` → `1.48.0` coherente

**Notas:** en T1 solo cambia el número de versión de los tres manifiestos; descripciones y listas son de T3. Mutantes que el executor debe ver en rojo: quitar `-c core.quotePath=false`, meter el `git diff` de `--rama` en un pipe sin `pipefail`, y aceptar un id desconocido.

**Review Focus:**
- Pathspecs con espacios internos legítimos: un argumento por línea, sin word-splitting (test `no_ascii_y_espacio`).
- `cd` al toplevel cuando se invoca desde un subdirectorio con mapa relativo: el mapa se resuelve antes del `cd` (test desde subdir dentro de `limpio`).
- Fatal de git (sin merge-base en `--rama`) → exit 2, nunca 1 ni 0 (test `rama_sin_merge_base`).
- Bloque ` ```pathspec fuera ` frente a secciones (test `en_seccion_y_fuera`).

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

**Verificación:** `grep -qx 'name: secciones' plugins/exo/skills/secciones/SKILL.md` → rc 0 (rc 1 antes); `bash scripts/check-skill-refs.sh` → exit 0; `EXO_BIN="$(command -v exo)" bash scripts/check-prosa-cli.sh` → exit 0; el ejemplo de `plantilla.md` copiado a un repo de juguete pasa `secciones-check` (lo hace el reviewer a mano)

**Review Focus:** (desprotegidos por decisión: prosa sin test; el reviewer los comprueba contra la spec)
- `mapa.md` cubre los 9 pasos de la spec § Movimiento `mapa`, incluido medir sobre `origin` y commitear el mapa en PR antes de lanzar.
- `lanzar.md`: re-entrante por `gh pr list --state all --head fabrica/simplifica-<id>-<sha7>`; ola 2 bloqueada mientras quede PR de ola 1 sin mergear; primera pasada = piloto de 2 secciones sin recursos compartidos; orden de host `start_session` → `claude -p -w … --permission-mode auto` → `codex exec -C <wt> -s workspace-write` → imprimir prompts; lista worktrees `locked` sin borrarlos.
- `plantilla.md` documenta la semántica de `*` sin `:(glob)`, el bloque `fuera`, `Medido:`, reglas de frontera y el criterio de mejora con su fuente.
- § Errores y degradación de la spec: sin `gh` solo imprime prompts; sin KB, criterio por defecto avisado en el mapa; `secciones-check` rojo ⇒ el mapa no se commitea; rama local por detrás ⇒ se mide sobre origin y se avisa.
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
- Modify: `engine/kb-template/core/core-index.md`

**Interfaces:**
- Consumes: skill `exo:secciones` @Task 2
- Consumes: `secciones-check <mapa> --rama <id> [--base <ref>]` @Task 1

**Tests:** ninguno

**Verificación:** `bash plugins/exo/scripts/test-fabrica-contrato.sh && bash scripts/test-versiones.sh && BASE=origin/main bash scripts/plugin-bump-gate.sh && bash scripts/check-skill-refs.sh && bash scripts/test-docs-vivos.sh` → exit 0; `grep -c secciones-check plugins/exo/skills/fabrica/SKILL.md` → ≥1 (0 antes); `grep -rniE 'nueve skills|Skills \(9\)' README.md plugins/exo/README.md docs/arquitectura.md plugins/exo/.claude-plugin/plugin.json plugins/exo/.codex-plugin/plugin.json .claude-plugin/marketplace.json` → rc 1 (hoy casa)

**Review Focus:**
- La sección nueva de `fabrica/SKILL.md` no altera los seis encabezados que exige `test-fabrica-contrato.sh` y dice: alcance = pathspecs, terreno código existente, rama `fabrica/simplifica-<id>-<sha7>` (renombrar con `git branch -m` si nació como `worktree-<n>`), `secciones-check <mapa> --rama <id>` en 0 antes del PR.
- «diez skills» en las tres descripciones; el nombre `secciones` solo donde ya hay lista de nombres (`plugins/exo/.claude-plugin/plugin.json`; Codex y marketplace no enumeran).
- Tabla de `plugins/exo/README.md` con fila `secciones` y título «Skills (10)», y su procedencia (`:219`, tabla de `:236`: fuente propia); `README.md:122` y diagrama mermaid `:85`; `docs/arquitectura.md:53` y §4.4; `engine/kb-template/core/core-index.md` (routing de proceso).
