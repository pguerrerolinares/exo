# Notas de fábrica — exo

Campaña arrancada el 2026-12-17 por Paul («quiero llevar fabrica a exo… sería cambiar exo:libre -> exo:fabrica»; «este desarrollo lo haces con fabrica 0.8.0, así lo puedes evaluar al finalizar»).
Alcance: una versión. Sustituir `exo:libre` por `exo:fabrica` en `plugins/exo/`.
Es la primera corrida real de los Workflows de la 0.8.0: lo que falle del mecanismo se anota aquí aparte de lo que falle del producto.

## Decisiones

- Decisión: cierre en PR, sin merge directo a `main` ni tag sobre `main` — exo lo usan compañeros y todo cambio entra por PR y CI — coste: Paul mergea a mano.
- Decisión: sin push hasta que Paul lo diga con sus palabras — regla del skill — coste: el CI no se ve correr y el PR no existe hasta entonces.
- Decisión: la rama nace de `origin/main` (3d941e7); el `main` local va por detrás (ec54aca) y no se toca.
- Decisión: `merge: pr` por defecto en `exo:fabrica`; merge y tag solos únicamente en repo personal o con `merge: auto` en `.fabrica/config.md` — es la guarda que ya tenía libre — coste: en repos personales hay que declararlo o cumplir la condición.
- Decisión: el token `**Modo:** libre` del header de los planes no se renombra — evita tocar `task-dag`, fixtures y tests — coste: un nombre de modo que ya no coincide con el skill; si el consultor o el deductivo muestran que deja doctrina anunciando un skill inexistente, se renombra.
- Decisión: el carril pequeño de libre se conserva dentro de `exo:fabrica` y es el recorrido por defecto; la campaña con Workflow se elige si se pide o si el producto es nuevo y grande — veredicto del consultor: ~32 USD y ~2 h por versión no son proporcionados a un cambio de una sesión, y es el único carril con eval — coste: un skill con dos recorridos; lo invalida que una campaña sobre un cambio de ≤3 ficheros cueste <5 USD y <30 min.
- Decisión: un solo PR (renombrar y sustituir), no dos — Paul pidió «cambiar libre -> fabrica» y el contenido de libre sigue vivo dentro de fabrica como carril pequeño, así que el fallback no desaparece — coste: si los Workflows nuevos fallan en manos de compañeros, se revierte el PR entero.
- Decisión: en repo de equipo, una versión por invocación y el tag `fabrica/vN` se pone tras mergear el PR — con squash el `commit_evaluado` no llega a `main` y las versiones se apilarían en ramas — coste: campañas multi-versión solo en repo personal o con `merge: auto`.
- Decisión: el prompt del evaluador queda en dos sitios (prosa en `agentes.md` para orchestrate y el carril pequeño; superset en `build.js`) con un test de frases ancla — los `.js` no pueden leer ficheros — coste: dos copias que mantener.
- Decisión: los Workflows de esta campaña corren desde la copia de la 0.8.0 de paul-profile, no desde lo que se está construyendo — lo que se evalúa es el producto nuevo con el mecanismo viejo.

## v1, plan (2026-12-17)

- plan.js 0.8.0 corrió entero a la primera: 5 agentes, 19 min, 456 k tokens de subagentes. El deductivo ejecutó un sandbox prototipo contra build.js y aplicó 7 cambios y 3 escenarios; el jq del paso 3 funcionó sobre el fichero de salida real.
- Apuesta de la versión: los prompts se prueban capturados con un sandbox Node sin dependencias, no leídos.
- Sospecha sin aplicar del deductivo que importa: el bloque Límites dice «el fichero que se te pida escribir» en singular y el evaluador fresco escribe un guion por escenario más un LEEME; un evaluador literal podría no escribirlos. Sin comprobar.

## Resultado v1 (49d0079)

- 12/12 por un evaluador aparte, mergeable, tres evaluaciones. build.js 0.8.0: 11 agentes, 40 min, 796 k tokens de subagentes; con plan.js, 59 min y 1,25 M tokens en total.
- Rondas: la 1 dejó e8 en rojo (`grep -c` contaba líneas y dos literales compartían una); el arreglo lo resolvió y subió la versión a 1.38.1 sin que nadie lo pidiera; el replay de la ronda 2 lo cazó como e1 en rojo; la 3 quedó limpia.
- Funcionó: el replay cazó una regresión metida por un arreglo; 0 guiones frágiles sobre 1 rojo de replay; repetí `todos.sh` a mano sobre 49d0079 y los 12 salen con exit 0. Olas en worktrees aislados e integrador: dos merges sin conflicto.
- Falló: el primer rojo era de la forma de la medida (contar líneas), no del producto, y arreglarlo costó dos rondas. Un escenario que mide con `grep -c` invita a arreglar el texto para la medida.
- No ejercitado: el rediseño por reincidencia (ningún escenario cayó dos veces). La apuesta «el rediseño converge» sigue sin medir.
- No visto correr: los Workflows nuevos de `plugins/exo/skills/fabrica/workflows/` con agentes reales (solo en el sandbox); `cargo test` del engine; workflow-lint (sin node_modules); el CI remoto; nada en Codex.
- Decisión: los guiones no se copian a `e2e/fabrica/v1/` — llevan rutas absolutas de esta máquina y la regresión ya vive en `test-fabrica-contrato.sh` y `test-fabrica-workflows.sh` — coste: la versión siguiente no hereda los 12 guiones.
- Decisión: sin tag `fabrica/v1` todavía — en repo con PR se etiqueta tras mergear.
- Abierto (molesto, de este cambio): el test de contrato cae con una copia suelta del skill fuera del repo; el sandbox da traza de Node si el script o el guion no existen; plan.js acepta una idea en blanco o numérica; `.fabrica/plan-v1.json` lleva 8 rutas `/home/` al diff del PR.
- Abierto (ya estaba): `test-review-package.sh` falla a veces en `sin_cache_previa`; va a issue.

## Captura sin /document a mano (2026-12-18, carril pequeño, engine 0.22.0, plugin 1.40.0)

Encargo: revisar, analizar y solventar los huecos de la captura automática. Medido sobre los journals desde el 15-dic (27 sesiones): 4 con commits y 0 `FileEdit` del agente principal quedaban `sin-trabajo` (45850ed2 en la propia KB por python+git, 981aa9cf commit+PR+release —su asiento real salió `sin-trabajo`—, ba86b8f4, be5e4a6d); el 77 % de los `Shell` del journal llega cortado a 200 B (7025/9067: la cifra del 72 % era del mismo orden; el 26 % de un consultor no se reproduce sobre el total). `git log HEAD --author` en el cwd del Stop recupera 3 de 3 medibles (ba86b8f4: worktree borrado, sin dato). Sesiones con 0 ediciones y 0 commits en la muestra: ninguna salvo la sesión en curso, así que el choque entre consultores (Bash-only dentro o fuera del denominador) se resuelve por la señal y no por la herramienta.

### Decisiones
- Decisión: trabajo = ediciones OR commits propios (`user.email` del repo del cwd, alcanzables desde `HEAD`, `--since` inicio del tramo, `--until` su último registro, sin merges, sin los del barrendero) — el journal no permite ver un commit (77 % de comandos cortados) y git sí — si está mal: más del 20 % de los tramos que pasan a `trabajo` solo por commits no tienen ningún `Bash` con `git`/`gh` en el journal (contaminación por rebase/pull de sesiones concurrentes), o aparecen asientos `sin-trabajo`/`solo-shell` en sesiones con `gh pr create` en el journal (commits en una rama abandonada que `HEAD` no alcanza). El deductivo midió en repos de juguete los dos casos; el reflog de `HEAD` los evitaría a cambio de más parsing y sin dato con el worktree borrado.
- Decisión: Bash-only sin commit fuera del denominador, contadas aparte (`sin_trabajo_con_shell`, razones `solo-shell` y `cwd-ausente`) — con el detector por commits, las Bash-only que trabajaron ya entran; lo que queda es lectura o consultoría — si está mal: `sin_trabajo_con_shell` supera el 15 % de las sesiones con trabajo en 14 días y un muestreo de 10 de ellas encuentra cambios de ficheros sin commit hechos por shell (`sed -i`, `cat >`).
- Decisión: con el cwd en la propia KB, un commit propio es memoria `manual` — 45850ed2 destiló la KB por python+git sin `exo write` y sin `Edit`, invisible a marca-kb — si está mal: asientos `manual` sin marca `kb-escrita` en su tramo cuyos commits del tramo no son de esa sesión (un `/document` concurrente firmado por el mismo dueño).
- Decisión: `marca_kb` anota una marca por escritura en la KB (el centinela sigue siendo uno por sesión, lo lee document-remind.sh) — el barrendero la busca por tramo y con una sola el segundo tramo documentado a mano salía `auto` y duplicado — si está mal: journals que pasan de 2 MB por marcas (la lectura del barrendero empieza a truncar); medible con `ls -S ~/.exo/state/sessions`.
- Decisión: `ficheros:` del apunte solo con rutas bajo la raíz del repo y las de fuera contadas (`(+N fuera del repo)`) — las absolutas de la KB y del scratchpad no dicen qué se hizo en el repo — si está mal: una sesión que trabaja en otro repo por rutas absolutas deja apuntes `solo-rutas` vacíos de ficheros; medible con `fuera del repo` en más del 30 % de las entradas.
- Decisión: las decisiones no las extrae el engine; `/distill` (paso 3b nuevo) consume la bandeja desde `distill/last` y las saca del transcript por el `sid8` — v2 ya decidió no repartir texto del modelo sin conciliar, y quien lee el transcript con criterio es un LLM con la sesión entera, no un recorte de 5 líneas — si está mal: en la primera pasada de `/distill` tras este cambio, menos de 3 de cada 4 apuntes de la última semana encuentran su transcript (`ls ~/.claude/projects/*/<sid8>*.jsonl`), o lo consolidado de ellos no recupera al menos la mitad de lo que habría escrito `/document` (muestreo ciego de 10).
- Decisión: `exo captura tasa` mide la consolidación (apuntes `auto` del libro con su bandeja en esta KB, promovidos tras el commit de `distill/last`) y se da por `invalidada` (motivo `consolidacion`) si el más viejo pasa de 14 días, con cualquier número de sesiones — la tasa sola tiende a 1,0 por construcción y no veía que la bandeja no llega a ninguna nota que se lea — si está mal: `/distill` mueve el tag sin consumir la bandeja (la tasa vuelve a ser un falso verde) o el veredicto queda en `invalidada` más de una semana seguida sin que nadie corra `/distill` (el aviso no mueve a nadie y habría que lanzar el auto-distill).
- Decisión: `acierto` de la entrega sigue publicado sin umbral — no hay línea base de qué fracción de ficheros se retoma sin entrega, y un umbral sin ella es inventado — si está mal: con ≥20 sesiones con trabajo y ficheros, el acierto con entrega no se distingue del de sesiones con `entrega = false`; entonces la entrega no aporta y se apaga.
- Decisión: el asiento real de 981aa9cf (`sin-trabajo`, engine 0.21.0) no se reescribe — el libro es append y reescribirlo sería falsear la línea base — coste: la tasa de estos 14 días infravalora en una sesión.
- Ruling del deductivo aplicado: los commits del barrendero (`log(sesiones): captura automática …`) se excluyen; sin eso, toda sesión con el cwd en la KB en cuyo tramo se barriera otra salía `manual`.

### Visto correr
- `cargo test` completo (0 fallos), `cargo clippy --all-targets -D warnings` limpio, `cargo fmt`.
- 14 mutantes sobre lo nuevo, todos caen (detector, autor, cwd en KB, commits del barrendero, `solo-shell`, `cwd-ausente`, ficheros de fuera, `--until`, motivo `consolidacion`, tag, filtro por KB, contador, umbral, marca por escritura).
- `scripts/test-plugin.sh` 22/22, `test-document-remind.sh` 53/53, `check-prosa-cli`, `check-skill-refs`, `test-docs-vivos`, `test-rutas-personales`, `plugin-bump-gate` (1.39.0 → 1.40.0).
- `exo captura tasa` del binario nuevo sobre el estado real (solo lectura): consolidación `al-dia`, 1 apunte sin consolidar, último /distill 2026-12-16.

### Review y evaluación
- Evaluador fresco (CLI real, `exo hook claude` con JSON, tmpdir aislado): **9/9** (A1–A8 y regresión) sobre f3c02e5.
- Reviewer fresco: 0 Critical, 2 Important, 3 Minor. Arreglados en el commit siguiente, con test y mutante visto caer: I1 (ruta relativa de Codex `apply_patch` contada como de fuera: ahora se une al cwd), I2 (todas las rutas fuera: el apunte dice `ficheros: N fuera del repo`), M1 (`-n 5` cortaba antes de quitar los commits del barrendero).
- Límites declarados, sin arreglar: dos KB del mismo autor comparten nombre de bandeja y la consolidación de una cuenta los apuntes de la otra (el asiento no guarda la KB); una KB en un subdirectorio de un repo nunca da `cwd_en_kb`; un commit en el mismo segundo que el primer registro del tramo cuenta como del tramo (`--since` inclusivo, granularidad de 1 s; hacerlo exclusivo perdería el commit cuando el primer registro es el propio Bash del commit).
- Los tests de hitos con `sleep(1100 ms)` fallaron una vez bajo la carga de los mutantes y pasan 3/3 en frío: son de reloj, ya estaban así.

### No visto correr
- El barrendero nuevo sobre sesiones reales (no se ha barrido nada con 0.22.0: barrer escribe en la KB real).
- El paso 3b de `/distill` ejecutado por un agente sobre la KB real.
- CI remoto; Windows/macOS (el detector usa `git log` y `fs::canonicalize`, sin código por plataforma).

## exo poda lo que acumula (2026-12-18, carril pequeño en dos PRs, plugin 1.41.0 y 1.42.0)

Encargo: que el plugin deje de acumular tests de relleno, reglas duras sin check y comentarios normativos. Spec: `docs/superpowers/specs/2026-12-18-poda-lo-que-acumula-design.md` (Enfoques, Rulings e invalidación pre-registrada).

### Visto correr
- PR 1: `test-task-dag` 47/47, `test-red-gate` 22/22, `test-review-package` 95/95, el resto de `plugins/exo/scripts/test-*.sh` y los gates de `scripts/`.
- PR 2: `cargo fmt`, `clippy -D warnings`, `cargo test` entero; `exo rules --coverage` sobre la KB real: 186 reglas, 0 con `check:`.
- `evals/poda-normativos`: 4 corridas (sonnet, 2 con sección y 2 sin), 4/4 adjudicadas y correctas en todas. No distingue brazos.

### No visto correr
- `evals/poda-tests` (preparado, sin correr). El delta-kill con una herramienta real (solo el stub de cargo-mutants). La conducta de `exo:tdd`, `exo:plan`, implementer y `/distill` con los textos nuevos.

### Review y evaluación
- Evaluador fresco: **6/6** sobre 7c2f731. Un defecto (TAB tras rutas con espacios en `## NORMATIVOS`), arreglado.
- Reviewer fresco: 0 Critical, 1 Important, 8 Minor. El Important era una segunda banda sin salida (`Tests: ninguno` con una `Verificación` que ya pasaba): arreglado con el estado `sin testigo:`. Minor arreglados: M1, M2, M3 (nota), M5, M6, M7. Sin arreglar: M4 (delta negativo si el diff borra tests: sale el número, sin candidato) y M8 (el lint da por buena una `Verificación` sin comando si la línea siguiente trae backticks).
