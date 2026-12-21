# Skill `secciones`: partir un repo para fábricas en paralelo

Fecha: 2026-12-21. Origen: sesión de bizkaia-now en la que el orquestador
partió a mano el repo en secciones (`bizkaia-now/docs/fabrica/secciones.md`)
para lanzar fábricas de simplificación en paralelo. Paul pidió hacerlo
repetible y que lo consuma un orquestador que lance las campañas.

## Intención

Paul quiere simplificar y optimizar un repo entero con varias sesiones de
`exo:fabrica` a la vez, sin que se pisen ficheros, y que el reparto y el
lanzamiento no dependan de que él copie prompts a mano. Éxito: una invocación
deja un mapa verificable en el repo; otra lanza una sesión por sección de la
ola actual; cada sesión cierra en un PR cuyo diff no sale de su sección.

Alcance cerrado: solo campañas de simplificación/optimización. El reparto
vive en un fichero propio del skill (`mapa.md`) para generalizar después
moviendo un fichero.

## Enfoques

Consultor (`exo:consultor`, 2026-12-21) sobre cuatro vías más la suya:

- **A. Solo mapa, el usuario lanza.** Es la degradación de la elegida; sola
  no cumple «que lo lance un orquestador».
- **B. `exo:orchestrate` consume el mapa.** Descartada: una fábrica despachada
  como subagente pierde su carril pequeño (`exo:executor` lleva
  `disallowedTools: Agent`; a profundidad >1 no se inyectan reglas duras);
  `task-dag` no entiende exclusiones y serializaría B1/B2 en falso (probado en
  `mktemp -d`); orchestrate integra en una rama y aquí se quiere un PR por
  sección.
- **C. Workflow que despliega una fábrica por sección.** Viable pero
  prematura: tercera copia del carril pequeño (tras `fabrica/SKILL.md` y
  `build.js`), no corre en Codex, implementa un executor con brief en vez del
  agente principal.
- **D. Modo dentro de `fabrica`.** No: la mitad del valor (partir, medir,
  detectar choques) no es fábrica, y `fabrica/SKILL.md` ya ronda 12 KB.
- **E (elegida, del consultor). Skill nuevo con mapa en pathspecs de git,
  validado por script, y lanzador de sesiones top-level.** Paul firmó el
  enfoque el 2026-12-21.

`Simple: skill que escribe el mapa con pathspecs, lo valida con git ls-files y lanza una sesión top-level por sección; el estado es gh pr list — deja fuera: reanudar sesiones muertas sin intervención, arreglos que cruzan secciones, hosts sin sesiones ni CLI headless (ahí imprime prompts) — no basta porque: basta — se complica cuando: ≥3 de 12 sesiones de una ola mueren sin PR o cierran sin reviewer/evaluador`

Es un instrumento con actor: el usuario lo invoca al planificar una campaña
(minutos por ejecución, local). `secciones-check` lo corren el skill al
escribir el mapa y cada fábrica antes de su PR.

## Invalidación (pre-registrada, del consultor)

- **Pasar a C (Workflow):** en una ola, ≥3 de 12 sesiones mueren sin PR, o
  alguna cierra sin transcripts de reviewer y evaluador.
- **Pasar a B:** una sonda demuestra que un subagente `general-purpose` tiene
  `Agent` y su hijo recibe `## Reglas duras`.
- **El formato del mapa no basta:** algún PR de sección mergeado tiene en
  `git diff --no-renames --name-only <base>...<rama>` ficheros fuera de los
  pathspecs de su sección (lo que `secciones-check --rama` debió parar).
- **Host 2 de `lanzar` cae:** en el piloto, una sesión de `claude -p` no
  carga el skill de fábrica (stream-json sin la invocación); quedan
  `start_session` o imprimir prompts.

## Diseño

### Piezas (`plugins/exo/skills/secciones/`)

| Fichero | Qué |
|---|---|
| `SKILL.md` | Router de dos movimientos: `mapa` y `lanzar`. Disparo: el usuario pide partir un repo para fábricas en paralelo, o lanzar la ola siguiente de un mapa. |
| `mapa.md` | Cómo partir: ver abajo. |
| `plantilla.md` | Formato del mapa. |
| `lanzar.md` | Host, prompt por sección, qué se lanza y qué no. |
| `scripts/secciones-check` | Bash determinista: disjunción, huérfanos y diff de rama. |

### Movimiento `mapa`

1. `git fetch` y medir sobre `origin/<principal>`, nunca sobre la rama
   local (en bizkaia-now la local iba 150 commits por detrás).
2. Tamaño por área (líneas de código y de tests) y acoplamiento entre
   paquetes (imports cruzados). Objetivo orientativo: secciones de 3-6 k
   líneas de código; partir por cohesión, no por tamaño.
3. Lo que importa casi todo el mundo (núcleo, modelos/esquema, contratos
   compartidos, shell de la app, CI, dependencias) va a **ola 2**, en
   secciones que no se pisan entre sí. El resto, **ola 1**.
4. Cada sección declara sus **recursos compartidos** (lock de build, BD,
   emulador, puertos) para que el lanzador no venda paralelismo que no hay.
5. **Ramas en curso que chocan**: ramas y PRs abiertos con commits sobre
   `origin/<principal>`, cruzados con los pathspecs de cada sección.
6. **Criterio de mejora** sacado de la KB al generar el mapa (`exo search`
   y notas `core`), escrito literal en el mapa con su fuente. Sin KB: lista
   por defecto (least power, worse is better, estándar del stack, borrar sin
   apego, optimizar se mide).
7. Reglas de frontera fijas en la plantilla: solo tus ficheros; contratos
   congelados en ola 1 (API pública, esquema, sin migraciones, firmas que
   importa otra sección, sin dependencias nuevas); mismo comportamiento
   (goldens/snapshots no cambian); bugs fuera de alcance → issue.
8. Pistas de partida por sección (ficheros más grandes, código posiblemente
   muerto), marcadas como pistas, no tareas.
9. Escribir el mapa, correr `secciones-check` hasta que salga limpio
   (sin duplicados; huérfanos asignados o declarados fuera a propósito en un
   bloque `fuera`), commitearlo en una rama y abrir PR: las fábricas parten
   de `origin/<principal>` y no ven un mapa sin mergear.

### Formato del mapa (`docs/fabrica/secciones.md` por defecto)

Cabecera con commit medido y fecha. Tabla para humanos. Por sección:

````markdown
### B1 — Fuentes (sin Instagram)

Ola: 1 · Recursos: bd-test

```pathspec
src/pkg/extractors/
:(exclude)src/pkg/extractors/instagram*
tests/extractors/
```
````

Los bloques ` ```pathspec ` son los datos: una pathspec de git por línea,
`#` comenta. Un bloque ` ```pathspec fuera ` lista lo excluido a propósito
de toda sección. El id es lo que va tras `### ` hasta ` — `. La cabecera
lleva `Medido: <sha7> <AAAA-MM-DD>`: el `sha7` identifica el mapa.

Semántica que la plantilla dice en claro (medida con git 2.43): sin
`:(glob)`, `*` casa también `/` (`src/x/instagram*` casa
`src/x/instagram_dir/…`), que sirve para «el módulo y su carpeta»; con
`:(glob)` no cruza directorios. Un exclude necesita al menos una línea
positiva en el bloque.

### `secciones-check`

Comunes: hace `cd` al toplevel (las pathspecs son relativas al cwd), corre
git con `-c core.quotePath=false` (los nombres no ASCII salen entrecomillados
y rompen la comparación) y compara con `LC_ALL=C sort`/`comm`. Resuelve la
**base** con `--base <ref>` o, si no, el primero que exista de `origin/HEAD`,
`origin/main`, `origin/master` (en bizkaia-now y exo no existe
`origin/HEAD`); ninguno ⇒ exit 2.

- `secciones-check <mapa> [--base <ref>]`: mide sobre la base, no sobre el
  índice local (`ls-files` lee el índice y `ls-tree` rechaza `:(exclude)`):
  ficheros de una sección = `git diff --name-only <árbol vacío> <base> --
  <pathspecs>`, con el árbol vacío de `git hash-object -t tree /dev/null`.
  Sale 1 si un fichero cae en dos secciones (lo lista con ambas), si una
  línea positiva no casa ningún fichero (una pathspec muerta junto a otra
  viva pasa en silencio si no), o si hay huérfanos (en la base y en ninguna
  sección ni en `fuera`; los imprime).
- `secciones-check <mapa> --rama <id> [--base <ref>]`: diferencia de
  conjuntos `comm -23` entre `git diff --no-renames --name-only
  <base>...HEAD` y lo mismo restringido a las pathspecs de `<id>` (no se
  invierten pathspecs: un exclude no se niega). Sale 1 si queda algo fuera
  de la sección, salvo `.fabrica/` (ledger de fábrica, permitido).
  `--no-renames` porque con renombres `--name-only` solo da el destino y un
  `git mv` a otra sección pasaría limpio. Lo no commiteado no cuenta.
- Mapa ilegible ⇒ exit 2 con motivo: sin bloques, id duplicado, bloque sin
  línea positiva, línea con espacio o CR final (casa 0 ficheros), sin
  `Medido:`. Un fatal de git (sin merge-base, ref inexistente) ⇒ exit 2. Un
  check que no puede leer no dice verde.
- Sin dependencias más allá de bash, git y coreutils. Entra al índice como
  100755 (`test-exec-bit.sh`).

### Cambio en `fabrica`

Una sección corta en `fabrica/SKILL.md` (sin tocar los seis encabezados
que exige `test-fabrica-contrato.sh`): si la petición nombra «sección <ID>
de <mapa>», el alcance son esos pathspecs y las reglas del mapa, el terreno
es código existente, la rama es `fabrica/simplifica-<id>-<sha7>` (el `sha7`
del mapa; si la sesión nació en otra rama, p. ej. `worktree-<n>` de
`claude -w`, la renombra con `git branch -m`) y, antes de abrir el PR,
`secciones-check <mapa> --rama <id>` tiene que salir 0. El `sha7` en la rama
evita que el PR mergeado de una campaña anterior dé la sección por hecha.

### Movimiento `lanzar`

1. `git fetch`. Leer el mapa y, por sección,
   `gh pr list --state all --head fabrica/simplifica-<id>-<sha7>` (casa la
   rama exacta, medido): abierta, mergeada o sin PR.
2. Ola actual = la menor con secciones sin PR mergeado. La ola 2 no se lanza
   mientras quede un PR de ola 1 sin mergear (lo dice y para).
3. Lanzar solo las secciones de la ola actual sin PR (re-entrante).
4. **Primera pasada de un mapa: piloto** con 2 secciones sin recursos
   compartidos. Las demás, en la pasada siguiente, tras ver los dos PRs con
   transcripts de reviewer y evaluador.
5. Host, el primero disponible:
   1. `start_session` (app de escritorio): una sesión por sección, worktree propio.
   2. `claude -p -w fabrica-simplifica-<id> --permission-mode auto "<prompt>"`
      en background (medido: los tres flags coexisten, `-p` carga los
      plugins instalados, el worktree sale de `origin/main` en
      `.claude/worktrees/<n>` con rama `worktree-<n>`).
   3. `codex exec -C <worktree> -s workspace-write "<prompt>"` en un
      worktree creado antes desde la base.
   4. Ninguno: imprime los prompts.
6. Prompt por sección en lenguaje natural, sin depender de que un slash se
   expanda en `-p` (no verificado): «Usa el skill exo:fabrica para la
   sección `<ID>` de `<mapa>`; rama `fabrica/simplifica-<id>-<sha7>`;
   recursos compartidos: …».
7. Al terminar, `lanzar` lista los worktrees que `claude -w` deja `locked`;
   no los borra.

Ruling (orquestador, 2026-12-21): `--permission-mode auto` en headless —
mantiene clasificador y guards sin parar la sesión; `acceptEdits` se para
en el primer Bash nuevo y `dontAsk` deniega lo no preautorizado — coste si
está mal: una sesión ejecuta de más dentro de su worktree; se cambia con un
flag.

## Errores y degradación

- Sin `gh`: `lanzar` no puede saber el estado; lo dice y solo imprime
  prompts.
- Sin KB: criterio por defecto, avisado en el mapa.
- `secciones-check` rojo al escribir el mapa: no se commitea el mapa.
- Rama local por detrás de origin: se mide igual sobre origin y se avisa.

## Tests

- `plugins/exo/scripts/test-secciones-check.sh` (patrón de los `test-*.sh`
  del plugin): repo git temporal con remoto falso (sin `origin/HEAD`, con
  `origin/main`) y fixtures: disjunción limpia, fichero en dos secciones,
  `:(exclude)`, `*` que cruza `/`, nombre no ASCII, línea muerta junto a una
  viva, huérfano, huérfano en `fuera`, fichero solo en el índice local (no
  cuenta), mapa ilegible (sin bloques, bloque solo exclude, espacio final:
  exit 2), sin base resoluble (exit 2), `--rama` dentro (0), fuera (1),
  `git mv` a otra sección (1), solo `.fabrica/` fuera (0).
- `scripts/check-skill-refs.sh` y `check-prosa-cli.sh` (con `EXO_BIN`)
  verdes; `test-fabrica-contrato.sh`, `test-versiones.sh` y
  `test-exec-bit.sh` verdes.
- `lanzar` no tiene test automático (es prosa con llamadas al host): se
  acepta en el piloto.
- Aceptación real (fuera del PR de exo): reescribir el mapa de bizkaia-now
  en este formato y lanzar el piloto con B3 y B5.

## Cierre en exo

- Versión minor (1.47.1 → 1.48.0, gate `plugin-bump-gate.sh`) igual en
  `plugins/exo/.claude-plugin/plugin.json`,
  `plugins/exo/.codex-plugin/plugin.json` y `.claude-plugin/marketplace.json`
  (`test-versiones.sh`), con la descripción («diez skills», lista) en los
  tres.
- Listas de skills: `plugins/exo/README.md` (tabla, «Skills (10)»),
  `README.md` raíz, `docs/arquitectura.md` §4.4. Codex no enumera skills
  (medido): nada más que tocar ahí.

## Fuera

- Reanudar sesiones muertas sin intervención (relanzar = volver a invocar).
- Arreglos que cruzan secciones (van a issue).
- Campañas que no sean de simplificación.

## Decisiones del orquestador tras el builder check y el consultor

- Bloque con solo excludes, o espacio/CR final ⇒ exit 2 (no `.` implícito).
- Sección que no casa ningún fichero ⇒ exit 1, sin escape: las secciones se
  hacen de ficheros que existen; un escape para «vacía a propósito» es un
  caso que aún no apareció (simple primero).
- `.fabrica/` es la única ruta permitida fuera de la sección en `--rama`.
- Base por fallback `origin/HEAD` → `origin/main` → `origin/master`.
- Rama con el `sha7` del mapa; prompt en lenguaje natural, no slash.
- Coste: las sondas del consultor sobre `claude -p` gastaron cuenta real
  (0,76 USD la primera); el piloto es la única sonda más prevista.
