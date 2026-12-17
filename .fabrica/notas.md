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
