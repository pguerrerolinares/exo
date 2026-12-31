# plugin `exo`

Framework de trabajo agéntico con memoria persistente: el proceso de trabajo
completo (diseño, plan, ejecución, TDD, debug, verificación, cierre de sesión,
consolidación) más una capa de reflejos que activa ese conocimiento
procedural **en el punto de acción**, no como prosa pasiva esperando recall.

Cada skill es un `SKILL.md` de disparo (`name` + `description`) con reference
files en su directorio (progressive disclosure). Patrón único de degradación:
si no hay engine o KB, defaults y un aviso visible; nunca se bloquea la tarea.

Diseño: `docs/superpowers/specs/2026-07-17-prep-m3-process-skills-design.md`.
Gold de paridad de movimientos: `evals/prep-m3/gold/`. El detalle de cada
script vive en su cabecera, que es lo que se mantiene al día; este README
solo da el mapa.

## Skills (13)

| Skill | Qué hace |
|---|---|
| brainstorm | Explora intención, requisitos y diseño en diálogo antes de implementar; termina en spec escrita y aprobada. Trae la plantilla del consultor de campo (`consultor-brief.md`), que usan también plan y la review adversarial de spec. |
| factory | Fábrica autónoma (modo startup), opt-in: de una idea a un cambio construido y evaluado sin firmas del usuario hasta el PR. Tres recorridos: carril **pequeño** (por defecto, sin Workflow: brief con aceptación, deductivo, implementa el agente principal, reviewer propio y evaluador frescos a la vez), carril **grande en prosa** (tres scouts, plan con `**Modo:** libre`, deductivo y orchestrate en paralelo con `task-brief --adelanta`) y **campaña con Workflow** (`workflows/plan.js` y `build.js`, opt-in o producto nuevo y grande). Sin la herramienta Workflow usa los dos primeros. Distingue terreno: en producto nuevo, ambición en la apuesta y la construcción mínima que la prueba, y usa el divergente; sobre código existente, cambio mínimo, sin tocar interfaces ni comportamiento no pedidos, regresión en la aceptación y cierre en PR. Sin debate entre agentes. Prompts y límites de cada subagente en `agentes.md`. El flujo guiado (brainstorm con spec aprobada) sigue siendo el default. |
| plan | De spec a plan-contrato: tareas con ficheros, interfaces y tests con aserciones, **sin cuerpos de código**, para un ingeniero capaz que conoce la interfaz y el test. |
| orchestrate | Ejecuta planes multi-tarea: un ejecutor fresco por tarea, review en dos etapas por tarea y review final whole-branch, con ledger durable. Si el plan trae `## Aceptación`, cierra con un evaluador que usa el producto. Scripts en `skills/orchestrate/scripts/`: `task-dag`, `task-brief`, `sdd-workspace`, `red-witness`, `review-package`, `rulings-collect`. Referencias: `olas.md`, `despertar.md`. |
| tdd | Test primero, verlo fallar por la razón esperada, código mínimo, verde, refactor. |
| debug | Dos puertas: bug o test que falla, y atasco o pre-grind (mismo error ≥3 veces, dos fixes con la misma premisa, terreno desconocido). Root cause y recon antes de computar. |
| verify | Evidencia fresca del comando antes de cualquier claim de «completo» o «arreglado», antes de commitear o aceptar el trabajo de un subagente. |
| document | Extrae decisiones, aprendizajes y patrones de la sesión y los guarda en la KB según el contrato de routing; commit scoped al cerrar. Si el gate de presupuesto muerde, lanza el subagente de `auto-distill.md`. |
| distill | Consolidación offline de la KB (sleep-time compute manual): colapsa bitácoras en destilados, chequea presupuestos, promueve doctrina a core. |
| sections | Parte un repo en secciones disjuntas (mapa de pathspecs de git en `docs/sections.md`, verificado por `sections-check`) y lanza una sesión de `exo:factory` por sección y por ola, en paralelo y sin pisarse ficheros. Re-entrante: el estado es `gh pr list`. Movimientos `mapa` y `lanzar`, con `plantilla.md`. Script en `skills/sections/scripts/`: `sections-check`. |
| coordinate | Lleva una tanda de trabajo repartida en sesiones sin programar: agrupa issues en lotes de ficheros disjuntos, los lanza, comprueba lo que vuelve y propone el orden de merge. `desatendida.md` es la variante con `scripts/factory-dispatch.sh`, sin nadie delante. Script en `skills/coordinate/scripts/`: `tanda`. |
| audit | Juzga en **solo lectura** lo que entregó una corrida autónoma: contrasta el PR con el transcript, muta el arreglo, mide una versión más simple y da un veredicto por PR o por bloqueo. Script en `skills/audit/scripts/`: `transcript`. |
| draft | Redacta un texto que otros van a leer y juzgar (memoria, candidatura, pitch) sin que el orquestador escriba prosa: expediente de hechos, cómo puntúa el lector, encargos cortos con las palabras literales del usuario, tres papeles (libre, experto, lector en frío) y un debate en tres rondas hasta la firma. |
| close | Cierra la sesión cuando el usuario lo pide: inventario, `document`, issues, limpieza solo de lo propio ya mergeado, informe y archivar. No archiva si queda algo en marcha o un pendiente sin guardar. |

Solo `document` y `distill` escriben en la KB; el resto no la tocan (`close` lo hace a través de `document`).

## Agentes

- **`exo:executor`** (`agents/executor.md`): ejecutor de tareas de
  implementación acotadas, con la doctrina de ingeniería en su system prompt
  (verificar antes de declarar hecho, commits limpios, escalera
  anti over-engineering). Lo despacha `orchestrate`.
- **`exo:consultor`** (`agents/consultor.md`): consultor de **solo lectura**
  (`disallowedTools: Edit, Write, NotebookEdit, Agent`) para decisiones de
  diseño. Su brief sale de `skills/brainstorm/consultor-brief.md`; lo usan
  brainstorm, plan y el reflejo `delegar-decision`.

## Capa de reflejos

Catorce comandos cableados en `hooks/hooks.json`, más el mod `hooks/register.ts`
(ver «Canal de reglas duras»). Agrupados por efecto:

- **Solo log**: miden, no tocan al agente.
- **Avisan**: inyectan `additionalContext` (recordatorio o contexto).
- **Reescriben**: `updatedInput` silencioso, solo sobre hechos parseados de
  alta confianza, nunca sobre juicio.
- **Deniegan o bloquean**: `permissionDecision: deny` o `decision: block`.

Invariantes:

- **Abstención por defecto**: un falso positivo cuesta más que el silencio.
  Un reflejo dispara solo con un trigger de alta confianza (sentinel
  1×/sesión, umbral o match estricto) y sale con `exit 0` y sin salida ante
  cualquier duda (sin `jq`, transcript ilegible, subagente…).
- **Bloquear solo en los hooks nombrados** (`exo hook` zero-residuo y secretos, `sdd-wake-guard`,
  `delegar-decision`, `subagent-bg-guard`), y siempre con tope y escape: un
  bloqueo por mensaje humano o por parada, o backoff tras denies repetidos,
  más un escape declarado (`[reserva: …]`, `--no-verify`, `/tmp`,
  `stop_hook_active`).
- **El logging nunca rompe**: best-effort (`>> log 2>/dev/null || true`).

El input de un hook `PreToolUse` trae `agent_id`/`agent_type` no vacíos solo
dentro de un subagente (`session_id`/`transcript_path` se comparten con el
padre), y es lo que permite declarar un reflejo parent-only o
subagent-aware.

Tabla exacta al cableado vivo (una fila por comando de `hooks.json`):

| Reflejo | Evento | Fichero | Efecto | Qué hace |
|---|---|---|---|---|
| red-gate | `PreToolUse:SubagentHandback` | `scripts/red-gate.sh` | solo log | Registra si un `exo:executor` entrega sin un testigo `red exit=[1-9]` propio (la línea testigo de `red-witness`, que `exo hook` anota en el journal con su `agent_id`; engine ≥ 0.17). Con `RED: n/a` (tarea sin tests) exige contraste: un testigo con exit≠0 y, después, uno con exit=0; si falta, `na-sin-contraste`. Promoción a deny pendiente de medir. |
| clean-orchestrator | `PreToolUse:WebSearch\|WebFetch\|navegación MCP (chrome, playwright, navegador de la app)` | `scripts/clean-orchestrator-research.sh` | avisa | Recuerda delegar el research a subagentes (parent-only, 1×/sesión, no en apps locales). |
| exo-recall | `SessionStart` | `exo hook claude SessionStart --min 0.19.0` | avisa (inyecta) | Inyecta la sección `## Contrato de memoria` del `core-index` servido por el engine (tope 1.500 B; sin actividad reciente ni `## Cores`), el `## Mapa de la KB` (ver `[uso]`) y registra `kb-piezas`; reafirma reflejos tras `compact`; avisa de un gate de `/document` pendiente y de superpowers habilitado; escribe el testigo `ss-<sid>`; guard **captura-arranque**: promueve los borradores que quedaron sin cerrar (`exo captura barre`). Cae a un fallback embebido si el engine es < `ENGINE_MIN`. |
| estilo-directo | `SessionStart` | `scripts/estilo-directo.sh` | avisa (inyecta) | Inyecta la directiva estática de estilo de `estilo-directo.md`. |
| document-remind | `Stop` | `scripts/document-remind.sh` | avisa | Recordatorio (1×/sesión, con umbral de transcript) que depende de los centinelas junto al journal: con `captura.ok` anuncia que exo apuntará la sesión en la bitácora y deja `/document` solo para lo que deba ir al canon; con `kb-escrita.ok` calla; sin ninguno, el texto clásico de `/document`. Deja un evento `document-remind` con `variante=clasico\|captura\|callado`. Además hace de testigo de entrega de reglas (`ss-` vs `hb-`), sin que ninguno silencie al otro. |
| subagent-inject | `SubagentStart` | `scripts/subagent-inject.sh` | avisa (inyecta) | Inyecta doctrina por perfil y, según el perfil, las reglas duras (ver abajo). |
| exo-index | `Stop` | `exo hook claude Stop \|\| exit 0` | mantenimiento | Refresca el índice de la KB (best-effort; si no existe, solo lo crea cuando es solo de texto) y deja el borrador de captura de la sesión (guard **captura**, fuera de la KB). |
| exo-captura-cierre | `SessionEnd` | `exo hook claude SessionEnd \|\| exit 0` | mantenimiento | Guard **captura-cierre**: cierra el borrador y lanza desacoplado el barrendero (`exo captura barre`), que lo promueve a la bandeja `log/sesiones-<autor>.md` (tier log, sin revisar, commit local scoped, nunca push). Se apaga con `[captura] activa = false` o `EXO_CAPTURA=0`; `exo captura tasa` mide cuántas sesiones con trabajo dejan memoria. |
| exo-hook guards | `PreToolUse:Bash\|PowerShell\|Agent\|Task\|Edit\|Write\|NotebookEdit` | `exo hook claude PreToolUse \|\| exit 0` | reescribe / deniega / pide confirmación / avisa | Un solo comando del engine (`engine/src/hook/`) con siete guards. **regla-cuando**: entrega una regla dura con sublínea `cuando:` la primera vez que la llamada casa (deniega una vez en shell y al lanzar un agente; avisa en una edición), y solo si ningún otro guard dice nada en esa llamada. **git -C**: reescribe `cd <path> && git <lectura>` a `git -C` (en PowerShell también `Set-Location`, y no si la ruta lleva `~`). **zero-residuo**: deniega `git add -A`/`--all`/`.` sin pathspec. **secretos**: deniega una clave de forma inequívoca (prefijos de GitHub/GitLab/Slack/AWS/`sk-`, PEM con cuerpo) en el comando o en el contenido de `Write`/`Edit`/`NotebookEdit`, con los patrones del gate de `exo write`; URL con credenciales, Bearer/JWT y tarjeta solo se registran (`secretos-b`); escape: `exo:allow-secret` en la línea (`secretos-permitida`). **estado-compartido**: pide confirmación (`ask`) ante `git stash` (salvo `list`/`show`), `git checkout -- <ruta>`, `git restore` sin `--staged`, `git reset --hard` y `git clean -f`. **verify**: registra `git commit` sin test verde reciente (sin avisar). **search-first**: si el primer `Agent`/`Task`/`Edit`/`Write` de la sesión no fue precedido de una consulta (`exo search`/`targets`/`recall --query` por Bash o PowerShell, o un `Read` bajo la KB), con `[uso] bloqueo=true` lo deniega una vez (`search-first-deny`; el reintento pasa) y sin él avisa (1×/sesión, no en subagentes). |
| exo-compromiso | `UserPromptSubmit` | `exo hook claude UserPromptSubmit \|\| exit 0` | avisa (inyecta) | Con `[uso] compromiso=true`, texto fijo (≤ 300 B) que pide `KB: <ruta del mapa>` o `KB: no` como primera línea y consultar antes de actuar. No busca ni carga embeddings (coste = spawn, ~50 ms). Omite slash commands, mensajes no escritos por el usuario y prompts vacíos (`kb-compromiso omitido=`). Engine ≥ 0.18. |
| exo-hook journal | `PostToolUse:Bash\|PowerShell\|Read\|Edit\|Write\|NotebookEdit` | `exo hook claude PostToolUse \|\| exit 0` | solo log | Anota cada tool_use en el journal de sesión que leen verify y search-first. `Read` entra solo para que search-first cuente una nota abierta bajo la KB. Guard **marca-kb**: si la sesión escribe en la KB a mano deja `kb-escrita.ok` junto al journal. |
| exo-hook journal (fallo) | `PostToolUseFailure:Bash\|PowerShell\|Edit\|Write\|NotebookEdit` | `exo hook claude PostToolUseFailure \|\| exit 0` | solo log | Igual que el anterior para herramientas que fallan (el test rojo no cuenta como verde). |
| sdd-wake-guard | `Stop` | `scripts/sdd-wake-guard.sh` | bloquea | Con un ledger SDD activo y tareas de fondo vivas sin cron, pide un `CronCreate` que siga `skills/orchestrate/despertar.md`. |
| delegar-decision | `Stop` | `scripts/delegar-decision.sh` | bloquea | Bloquea el cierre del padre si cierra con propuesta + petición de visto bueno sin lanzar `Agent`/`Task` en el segmento ni `exo:consultor` desde el último mensaje humano. El texto del bloqueo ofrece delegar o, en modo libre (`exo:factory`), decidir y dejar el `Ruling`. Escape `[reserva: externo\|irreversible\|re-scope\|hecho-del-usuario\|pedido]` en cualquier parte del cierre; tope de un bloqueo por mensaje humano; requiere `python3`. |
| subagent-bg-guard | `SubagentStop` | `scripts/subagent-bg-guard.sh` | bloquea | Bloquea una vez el cierre de un subagente con tareas de fondo propias vivas y pide `TaskStop` o esperar sobre el log. |

Los guards de Bash y search-first viven en el engine (`exo hook claude`,
matriz guard×harness en `engine/src/hook/matriz.rs`). El `|| exit 0` hace que un
`exo` ausente no bloquee la herramienta; hasta que el engine sea ≥ `ENGINE_MIN`
(0.19.0) un `exo` viejo en el `PATH` los deja sin efecto. Sus suites de regresión
viven en `engine/tests/paridad/` y `engine/scripts/paridad-hook.sh`.

### Codex

El plugin también se instala en Codex (`.codex-plugin/plugin.json` apunta a
`hooks/codex.json`): seis eventos, todos `exo hook codex <evento>`, con el mismo
`--min` en `SessionStart` que `hooks.json`. Pasos y límites (roles con
`exo setup codex`, `PATH` de la sesión, verify solo log, sin detección de
superpowers ni testigo) en `docs/instalacion.md` §5.1 y `docs/arquitectura.md`
§4.3.1. Los `.sh` de arriba no corren en Codex.

## Uso de la KB: `[uso]`

Cuatro piezas para que el agente consulte la KB (spec `docs/superpowers/specs/2026-12-02-kb-uso-forzado-design.md`), conmutables en `~/.exo/config.toml`:

```toml
[uso]
mapa = true         # `## Mapa de la KB` tras el contrato en SessionStart
mapa_cap = 6500     # bytes del mapa; si no cabe, recorta el gancho antes que la línea
compromiso = false  # UserPromptSubmit: `KB: <ruta>` o `KB: no` antes de actuar
bloqueo = false     # search-first deniega una vez en vez de avisar
```

- **Defaults** (los de arriba): `mapa=true`, `compromiso=false`, `bloqueo=false`. Una clave ausente toma el default; una config inválida cae a ellos y deja `uso-config-invalida` en el reflex-log.
- **Mapa**: una línea por nota `core`/`stable` fuera de `archive/` (`título — gancho · ruta`), alfabético y por carpeta, con la raíz absoluta de la KB una vez en la cabecera (las rutas son relativas a ella y la sesión suele correr en otro repo); `exo recall --mapa` lo imprime. Sin embeddings ni índice.
- **Despliegue escalonado**, una semana por fase para atribuir el efecto a cada pieza: fase 1 solo `mapa`; fase 2 `mapa` + `bloqueo`; fase 3 las tres. El dueño sube de fase editando la config.
- **Medición**: cada arranque anota `kb-piezas mapa=0|1 compromiso=0|1 bloqueo=0|1`, y los guards `mapa-emitted`, `kb-compromiso`, `search-first`, `search-first-deny` y `search-first-ok via=`. `scripts/kb-uso.py [--desde AAAA-MM-DD] [--json]` los cruza con el `entrypoint` de cada sesión y da el % de sesiones que consultaron antes sin pasar por el deny (objetivo ≥ 50 %). Si el compromiso no mueve la cifra frente a mapa + bloqueo, se retira.

## Canal de reglas duras

Las reglas duras son las del dueño (globales, en `core/reglas-duras.md` de la
KB) y las del repo (sección `## Reglas duras` de su nota de proyecto), con un
máximo de 10 en cada lista. Llegan al agente por tres vías:

- **El mod `hooks/register.ts`** (`"modules"` de `hooks.json`): registra
  `session.start`, `prompt.submit`, `turn.complete` y `prompt.compose`, y en
  cada prompt inyecta «Reglas duras del dueño» y «Reglas duras del proyecto»
  (`exo rules --cwd`). Deja un latido `hb-<sid>` en `~/.exo/state/exo-rules/`.
- **`subagent-inject.sh` + `compose-inject.sh`**: componen el bloque por
  `agent_type` según `scripts/inject-profiles.json`. Las reglas duras entran
  en los perfiles `reducido` (`exo:executor`, `exo:consultor`) y `ejecucion`
  (`general-purpose`, `claude`); `Explore` y `Plan` reciben `divergente`, y el
  resto `doctrina`.
- **Testigo ss/hb**: `exo-recall` escribe `ss-<sid>` (lo que SessionStart
  decidió entregar) y `document-remind` lo compara con `hb-<sid>` (lo que el
  mod entregó). Si no coinciden, avisa de la degradación.

`exo rules` es el comando del engine: sin flags resuelve las reglas del
cwd; `--check` es el gate del máximo (exit 3 si una nota lo supera) y lo corre
el pre-commit de la KB; `--coverage` informa de cuántas reglas declara cada
nota y cuántas de ellas dicen qué las impone. Cada regla puede llevar debajo
una sublínea indentada `check: <ruta>` (estado `puntero`) o `check: juicio`;
sin ella es `sin_check`. La sublínea no cuenta para el máximo ni se entrega, y
`exo rules` avisa, sin fallar, si la ruta ya no existe en el repo.

Una regla puede llevar además una sublínea `cuando: <disparador>`. Con ella
sale del bloque de arranque (y del de los subagentes) y deja de contar para
el máximo de 10: el guard `regla-cuando` la entrega sola, una por llamada, la
primera vez que una llamada casa con su disparador en esa sesión y agente:

```
- Los mensajes de commit acaban con «Visto: …».
  check: juicio
  cuando: shell ^git( -[cC]( \S+)?)* commit( |$)
```

- `cuando: shell <regex>`: se compara con cada comando de la llamada (partida
  en `;`, `&&`, `|`…), ya sin el texto entre comillas que no se ejecuta, sin
  asignaciones ni `sudo`/`env`/`if` delante y con los espacios colapsados; `^`
  es el principio del comando. Lo que ejecuta otro shell (`bash -c "…"`,
  `ssh host '…'`) y el interior de `$(…)` son comandos más. No ve los
  argumentos entre comillas (una URL citada no casa), ni salta un envoltorio
  con opciones (`timeout 60 git …`, `sudo -u x git …`) o una ruta delante
  (`/usr/bin/git`): si los usas, escríbelo en la regex. Deniega la llamada una
  vez con la regla, para que llegue antes de ejecutarla; no depende de
  `[uso] bloqueo`. La regla se entrega con cualquier comando que case (la
  del ejemplo, también con `git help commit`), y cada disparo de más gasta la
  entrega antes de tiempo: ciñe la regex. Ante la duda entrega de más: un
  argumento sin citar que se llama como un shell (`--head fix/bash`) hace que
  las citas de ese comando cuenten como ejecutadas.
- `cuando: fichero <regex>`: sobre la ruta que edita `Edit`/`Write`/
  `NotebookEdit`, relativa a la raíz de su repo. Avisa junto al resultado de
  la edición; nunca la deniega.
- `cuando: agente`: al lanzar un subagente. Deniega una vez.

La regex es la del crate `regex`. Un `cuando:` que no vale (clase desconocida,
regex que no compila) deja la regla en el bloque y `exo rules` lo avisa. Cada
entrega queda en el reflex-log (`regla-cuando`), y tras compactar la regla
vuelve a entregarse. Una regla cuyo disparador no casa nunca con el acto real
no llega: mira sus disparos antes de fiarte. Pon `check:` antes que `cuando:`
y no pases de 10 reglas en total mientras alguna máquina que use la KB tenga
un engine anterior a 0.26: ese engine no conoce `cuando:`, sigue entregando la
regla al arranque y la cuenta para el máximo.

`scripts/cobertura-reglas.sh` suma al informe de `exo rules --coverage` los
repos con sesiones donde `exo rules` no entregó nada.

**Cuentas Team/Enterprise**: el guard integrado `cc-plugin-sec-default`
intercepta `prompt.compose` antes que el mod y Claude Code avisa en cada turno
(`its prompt.compose hook was skipped`). No se pierde función: las reglas
llegan por `prompt.submit`. Para quitar el aviso, pon la opción `composeHook`
del plugin a `false` (fila «Registrar el hook prompt.compose» de `/config`,
que guarda `pluginConfigs["exo@exo"].options.composeHook` en
`~/.claude/settings.json`). La org no se puede autodetectar en el registro
(`register()` no tiene `$`).

## Pre-commit de la KB y auto-distill

`scripts/kb-precommit.sh` es el pre-commit de la KB (se instala con
`ln -sf <script> <kb>/.git/hooks/pre-commit`). Juzga el index, no el working
tree, y corre `exo budget`, `exo ratchet --staged`, `exo rules --check` y las
comprobaciones de `tier`, `tags` (obligatorio en notas nuevas, aviso en las
modificadas) y wikilinks. Se salta con `git commit --no-verify`.

Cuando `/document` choca con el gate de presupuesto de una nota,
`skills/document/auto-distill.md` es el brief del subagente que la baja al
≤60 % del techo moviendo bloques verbatim en un worktree aparte y commitea
como `docs(kb): auto-distill`.

## Sustituir superpowers

exo absorbe los skills de superpowers (ver Atribución); con los dos
habilitados el agente recibe skills y hooks duplicados. Antes de usar exo en
una máquina que tenía superpowers, desactívalo (desactivar, no desinstalar:
se puede revertir):

```bash
claude plugin disable superpowers
```

`install.ps1` lo ejecuta por ti (`claude plugin disable <clave> --scope user`)
si superpowers está habilitado en el scope de usuario; opt-out con
`-KeepSuperpowers` o `EXO_DISABLE_SUPERPOWERS=0`. Si se te olvida,
`exo doctor` marca `superpowers_disabled` como `warn` (scope de usuario) y
SessionStart añade una línea de aviso (scopes usuario, proyecto y local; el
scope managed no se mira).

## Medición de falsos positivos

Cada disparo se loguea (best-effort) a `~/.exo/state/reflex-log.jsonl` vía
`scripts/_reflex-log.sh`. Para revisar:

```bash
plugins/exo/scripts/reflex-fp-review.sh   # digest por reflejo
```

Se pasa el volcado con `scripts/reflex-fp-adjudicate.prompt.md` a un agente
que clasifica TP/FP y da el **FP-rate por reflejo**. Gate de escalado: review
a ≥10 disparos o ~2 semanas; FP <20 % sano · 20–50 % afinar · >50 % retirar.

La latencia de `SessionStart` se midió el 2026-09-24 (p95 de `hook_ms`: 1671 ms
en W11, 1035-1173 ms en Linux) y no se ha vuelto a medir desde que `exo-recall`
resuelve reglas y avisos.

## Atribución

`exo` absorbe por destilación selectiva el catálogo de
[`obra/superpowers`](https://github.com/obra/superpowers) (MIT, © 2025 Jesse
Vincent — copia literal del LICENSE en `LICENSES/superpowers.LICENSE`) más
doctrina propia. brainstorm, plan, orchestrate, tdd, debug y verify son obras
derivadas por destilación de sus fuentes superpowers 6.1.1 + portes de
6.2.0–6.4.2 (writing-plans, writing-good-tests, Review Focus, Rulings);
factory, document, distill, sections, coordinate, audit, draft, close y la capa de reflejos son fuente propia (los workflows de `factory` se portan de la fábrica del usuario).

La escalera anti over-engineering del executor y el pase de over-engineering
del review (tags `delete|stdlib|native|yagni|shrink`) derivan de
[`ponytail`](https://github.com/DietrichGebert/ponytail) (MIT, © 2026
DietrichGebert — copia literal en `LICENSES/ponytail.LICENSE`).

| Skill | Absorbe de superpowers (MIT) | Absorbe propio |
|---|---|---|
| brainstorm | brainstorming | — |
| factory | — | propio, con los workflows portados de la fábrica del usuario: prior art, divergente y deductivo como formatos de salida, evaluador separado |
| plan | writing-plans | — |
| orchestrate | subagent-driven-development, executing-plans, dispatching-parallel-agents | blindspot pass (de `orchestrate-personal`), reviewer-dispatch escalado al riesgo del diff, ponytail (escalera anti over-engineering, pase de review) |
| tdd | test-driven-development + writing-good-tests | — |
| debug | systematic-debugging | dos puertas: bug y stuck/pre-grind |
| verify | verification-before-completion | gate de validación del padre de `orchestrate-personal` |
| document | — | propio |
| distill | — | sleep-time compute manual, propio |
| sections | — | propio |
| coordinate | — | propio |
| audit | — | propio |
| draft | — | propio |
| close | — | propio |
