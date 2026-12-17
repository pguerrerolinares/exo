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
