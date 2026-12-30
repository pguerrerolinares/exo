# Decisiones como PRs: una opción, un borrador

Fecha: 2026-12-30. Origen: segunda apuesta de la sesión «big-bets» sobre la
fábrica siempre activa (`2026-12-28-fabrica-siempre-activa-design.md`).

## Intención

Una issue que el triaje da por `decision` se queda esperando a que su dueño lea
una pregunta y conteste. Si la decisión se puede prototipar, la fábrica construye
las opciones y decidir pasa a ser mergear una.

**Éxito:** el dueño decide una `decision` construible mirando una tabla y un
diff, sin escribir la respuesta, y lo que no elige se recoge solo.

## Enfoques

- **Elegida: una corrida normal del despachador por opción, una por tick.**
  Reutiliza sin tocar la jaula, las comprobaciones por hechos, la búsqueda de
  secretos y la cuenta del gasto, y retomar un juego a medias sale gratis.
- **Una corrida que construye las tres.** Descartada: tres ramas en un clon, un
  presupuesto para las tres y un fallo que se lleva a las demás.
- **Corridas en paralelo.** Aplazada, ver «Fuera»: la fábrica lanza una cosa a
  la vez porque comparten el límite de uso de la cuenta.

`Simple: una sola corrida que deja las opciones en un comentario con pros y
contras (lo que ya hace el informe de una bloqueada, dispatch:239) — deja fuera:
código, comprobación y coste por opción — no basta porque: es texto del modelo,
decidir sigue siendo leer y contestar, y 9 de 15 siguen esperando — se complica
cuando: las opciones comparten base (tres corridas la repiten), una no cabe en
6 USD o hay varias issues de opciones a la vez.`

## Qué se construye

| Pieza | Qué hace |
|---|---|
| Triaje | A una `decision` le puede añadir `opciones`: dos o tres, con `id` (a, b, c), `titulo` y `renuncia`. Solo si son cambios de código alternativos comprobables en local. Con una, con cuatro o con ids repetidos se queda sin opciones, como hasta ahora |
| `factory opciones <repo> <n>` | La firma del dueño. Exige issue abierta, suya, sin etiqueta `factory:*` ni PR, y un triaje vigente que la dé por `decision` con opciones. Congela `plan.json` y pone `factory:options`. No hay construcción automática |
| Despachador | Una corrida por opción, en la rama `factory/issue-N-opt-<id>`, que acaba en un PR **en borrador** con `Closes #N` |
| Tabla | Con todas las opciones anotadas, un solo comentario en la issue |
| `recoger`, en el tick | Con la issue cerrada, cierra los borradores que sigan abiertos |
| `factory estado` | Los borradores salen en «Para decidir», nunca en la orden de mergear |

Nada se mergea ni se firma solo.

### Estado

Todo en `$FACTORY_STATE/opciones/<owner-repo>-<n>/`: `plan.json` (pregunta,
opciones y hash del triaje), un `<id>.json` por opción anotada, `tabla.md`,
`tabla.publicada` y `cerrada`. `<id>.json` sale con `mv`: está entero o no está.
Para repetir un juego se borra la carpeta.

### Selección

Una issue es de opciones si lleva la etiqueta, o si tiene plan y se lanza con
`--issue`. Con etiqueta y sin plan se salta y se dice. Orden: un juego empezado,
la cola `factory:ready`, un juego nuevo. No empieza otro juego mientras haya
borradores abiertos. El tope de PR abiertos cuenta issues: un juego ocupa un
hueco, y seguir uno empezado no espera al tope.

### Una opción

El prompt añade qué opción construir y quita la salida «pide una decisión de
producto». La issue conserva `factory:options`; solo se mueve `factory:running`.

| Qué pasa | Resultado |
|---|---|
| Pasa las comprobaciones | PR en borrador, título `[#N opción A] …`, `<id>.json` con `estado: pr` |
| Falla (bloqueada, presupuesto, tiempo, ficheros protegidos, secretos) | `<id>.json` con `estado: fallida` y el motivo. Sin comentario, sin `factory:blocked`, salida 1. Sigue la siguiente |
| Error del agente o señal | No se anota nada y se repite. La salida 3 sigue haciendo saltar el fusible |

Lo que mide el script, nunca el texto del modelo: líneas y ficheros del diff,
supresiones (`factory-supresiones.sh`), `total_cost_usd`, minutos y la salida de
`FACTORY_CHECK_CMD`. Esa orden la pone el dueño y corre en la jaula del agente,
con la rama ya leída: lo que ensucie no se publica y su fallo informa, no bloquea.

### La tabla

```
<!-- exo-factory -->
## Opciones para decidir: <pregunta>

| | Opción | PR | Comprobación | Diff | Supresiones | Coste | Tiempo | Renuncia (según el triaje) |
```

Una fila por opción; la de una fallida dice «no construida: <motivo>». La
comprobación es «pasa», «falla (n)» o «no medido: mira la CI del PR». Pie:
«Decidir es mergear uno. Al cerrarse esta issue la fábrica cierra los demás;
para ninguna, cierra la issue.»

Se compone solo con el plan y los `<id>.json`, pasa por `exo secrets` y se
publica una vez: `tabla.publicada` se toca después del comentario. Si el
comentario falla, lo repite el arranque siguiente antes de elegir nada. Sin
ningún PR, la issue pasa a `factory:blocked` con la tabla como informe.

### Recoger

Una regla sobre un hecho, sin LLM, después de mirar `STOP` y antes del tope
diario: si la issue está cerrada, `gh pr close` a cada borrador suyo abierto. La
rama solo se borra si sigue en el commit que anotó la fábrica.

### Ensayo

`FACTORY_SIN_PUBLICAR=1`, en los dos scripts: de `gh` solo pasan las lecturas y
la rama no se sube. Lo que se habría hecho queda en `gh-no-hecho.log`, la rama
en `refs/opciones/` del espejo y la tabla en `tabla.md`. Como la etiqueta no
llega a GitHub, las opciones se lanzan con `--issue`.

## Coste

Cada opción es una corrida entera contra el presupuesto del tick (6 USD) y el
tope diario (15 USD). Peor caso de un juego de tres, 18 USD: lo que no quepa hoy
se construye mañana. Como mucho tres borradores abiertos de más.

## Fuera de esta entrega

- **Construcción automática al triar.** La única entrada es `factory opciones`.
- **Repetir una sola opción.** Hoy se borra la carpeta y se repite el juego.
- Corridas en paralelo, la CI de cada PR dentro de la tabla, más de un juego a
  la vez, planes escritos a mano y un evaluador que compare el comportamiento
  entre opciones.
- El prompt de una opción sigue diciendo que el informe final se publica en la
  issue. En una opción solo se publica el motivo, en la tabla.

## Cómo se prueba

`scripts/test-factory.sh` y `scripts/test-factory-dispatch.sh`, con `gh`,
`claude` y `exo` falsos. Contra el código anterior fallan 96 de las 128
aserciones nuevas; las que pasan son canarios y negativas con su positiva al
lado. Casos:

- un borrador de opción no entra en «Mergear los que pasan» y sí en «Para
  decidir»; la orden `factory opciones` montada funciona;
- el triaje guarda las opciones y descarta las mal formadas; `opciones` rechaza
  una apta, una decisión sin opciones, un triaje caducado y una issue ajena o
  cerrada, sin escribir nada;
- tres ticks, tres corridas; en el tope diario no lanza ni publica, y después
  sigue por la que falta con una sola tabla;
- una opción fallida no bloquea ni comenta; un error del agente o una señal no
  dejan nada anotado;
- las cifras de la tabla salen del script aunque el agente escriba otras;
- una señal mientras se publica la tabla no deja una segunda;
- issue cerrada: cierra los borradores una vez y conserva la rama movida;
- el ensayo no escribe en GitHub ni en el remoto.

**No visto:** una corrida real. Ni el triaje real proponiendo opciones, ni
`gh pr create --draft` ni `gh pr close --delete-branch` contra GitHub.

## Invalidación

Medido en los cinco primeros juegos, con las carpetas de `opciones/` y sus issues
(umbrales propuestos al escribir esto: los fija el dueño):

- en tres o más el dueño decide sin mergear ningún borrador (contesta en la
  issue o la cierra) → construir no ahorra la respuesta, y el carril se retira;
- menos de la mitad de las opciones llegan a PR → el triaje llama construible a
  lo que no lo es;
- el borrador elegido necesita retoques antes del merge en más de la mitad → la
  tabla compara prototipos, no soluciones.
