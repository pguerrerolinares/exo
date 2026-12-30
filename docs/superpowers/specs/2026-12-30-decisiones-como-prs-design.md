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
la cola `factory:ready`, un juego nuevo. Un juego está empezado si tiene algo
anotado o pendiente, o un borrador suyo abierto. No empieza otro mientras haya
borradores de otra issue u otro juego a medias, tampoco con `--issue`. El tope
de PR abiertos cuenta issues: un juego ocupa un hueco, y seguir uno empezado no
espera al tope.

### Una opción

El prompt añade qué opción construir y quita la salida «pide una decisión de
producto». La issue conserva `factory:options`; solo se mueve `factory:running`.

| Qué pasa | Resultado |
|---|---|
| Pasa las comprobaciones | PR en borrador, título `[#N opción A] …`, `<id>.json` con `estado: pr` |
| Falla (bloqueada, presupuesto, tiempo, ficheros protegidos, secretos) | `<id>.json` con `estado: fallida` y el motivo. Sin comentario, sin `factory:blocked`, salida 1. Sigue la siguiente |
| Error del agente o señal | No se anota nada y se repite. La salida 3 sigue haciendo saltar el fusible |
| No se puede reservar la issue | No se anota nada: no ha gastado. Salida 2, se reintenta |
| La rama no sube o el borrador no se abre | `<id>.pendiente.json` con lo medido, el título y el cuerpo; la rama queda en `refs/opciones/` del espejo. Salida 2: el juego se para y sale en averías de `estado` |

Publicar a medias no gasta otra corrida. El arranque siguiente, antes de
construir nada: si hay un borrador abierto con esa rama, lo anota (con lo
pendiente si es el mismo commit; si no, con el diff de lo que dice GitHub, sin
coste ni minutos); si hay pendiente y la rama remota falta o sigue en el commit
anotado, sube la rama si hace falta y reintenta solo `gh pr create`. Mientras
falle, sale 2 y no pasa a la opción siguiente ni a la cola de ese repo: se sale
quitando `factory:options`. Una rama remota en otro commit no se reutiliza: la
opción se anota como fallida, igual que cualquier rama viva sin PR.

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

Se compone solo con el plan y los `<id>.json`. El texto del triaje (pregunta,
títulos, renuncias) y los motivos se publican sin el home de la máquina y con
las @menciones como código; el título de la opción en la cabecera del PR, igual.
La tabla pasa entera por `exo secrets` y solo después se recorta si no cabe en
un comentario. Se publica una vez: `tabla.publicada` se toca después del
comentario. Si el
comentario falla, lo repite el arranque siguiente antes de elegir nada. Sin
ningún PR, la issue pasa a `factory:blocked` con la tabla como informe.

### Recoger

Una regla sobre un hecho, sin LLM, después de mirar `STOP` y antes del tope
diario: si la issue está cerrada, `gh pr close` a cada borrador suyo abierto. La
rama solo se borra si sigue en el commit que anotó la fábrica. No recoge con una
corrida en marcha, ni da por recogido un juego si un cierre falla o la lista de
PRs no se entiende. Una issue que vuelve a estar abierta deja de estar recogida:
el dispatcher borra la marca `cerrada` al verla.

### Ensayo

`FACTORY_SIN_PUBLICAR=1`, en los dos scripts: de `gh` solo pasan las lecturas y
la rama no se sube. Lo que se habría hecho queda en `gh-no-hecho.log`, la rama
en `refs/opciones/` del espejo y la tabla en `tabla.md`.

Ensayo y real no comparten estado. El ensayo pide un `FACTORY_STATE` explícito,
vacío o de otro ensayo, y lo marca con el fichero `ENSAYO`; una corrida real se
niega a entrar en un estado marcado, y un ensayo en uno que no lo está. Como la
etiqueta no llega a GitHub, el tick del ensayo no lanza corridas y el dispatcher
solo acepta `--issue`: desde la cola reconstruiría la misma issue en cada
arranque.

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
lado. La revisión añadió 59, de las que 44 fallaban antes de su arreglo. Casos:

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
- el ensayo no escribe en GitHub ni en el remoto, tampoco desde
  `scripts/factory`; no entra en un estado real ni una corrida real en el suyo;
- un borrador propio sin anotar se anota sin construir otra vez, también con
  `--issue`; si su commit no se conoce, no se anota nada;
- un `gh pr create` o un push que fallan dejan la opción pendiente, el juego
  parado y el motivo en `estado`; después solo se termina de publicar;
- una ruta local o una @mención del triaje no llegan a la tabla ni al PR; un
  secreto que un recorte partiría tampoco;
- un cierre que falla o una lista de PRs ilegible no dan el juego por recogido.

**No visto contra GitHub de verdad** (los falsos de `gh` dicen lo que se supone
que hace, no lo que hace):

- `gh pr create --draft`, y su fallo donde el plan del repo no admite borradores;
- que `gh pr list` devuelva `headRefOid` y `url` como los espera la reanudación,
  y cuánto tarda en aparecer en esa lista un PR recién abierto;
- `gh pr close --delete-branch` y `gh issue view --json state`;
- que GitHub no notifique una @mención escrita como código;
- el push de un commit suelto (`<sha>:refs/heads/…`) al reintentar una rama.

Límite conocido: un `SIGKILL` entre el comentario y `tabla.publicada` deja dos
tablas.

## Ensayo real (2026-12-30, issue #378)

Con `FACTORY_SIN_PUBLICAR=1`, agentes de verdad y un `gh` de solo lectura, sobre
el código de `55a4030` (antes de los arreglos de la revisión):

| Opción | Comprobación | Diff | Coste | Tiempo |
|---|---|---|---|---|
| A: `delegar-decision` a solo registro | pasa | +146 −77 en 12 ficheros | 3,29 USD | 11 min |
| B: retirar `delegar-decision` | pasa | +95 −982 en 23 ficheros | 3,65 USD | 16 min |
| C: dejarlo bloqueando | pasa | +124 −15 en 8 ficheros | 3,16 USD | 21 min |

Total declarado 10,36 USD (triaje 0,25 en tres pasadas) y 50 min de
construcción. Escrituras intentadas en GitHub: 0. Los tres diffs hacen lo que
dice su título. La comprobación fueron las suites de los dos gates y
`test-hooks-json.sh`.

Lo que enseñó:

- **El triaje no es estable**: la misma issue salió con opciones en 1 de 3
  pasadas; en las otras dos, `decision` sin opciones. Sin arreglar.
- **La mitad común se construye tres veces y diverge**: las tres opciones
  acotan `red-gate` igual de intención y distinto de código (los tests de una
  fallan contra el script de otra). Elegir A, B o C elige también una variante
  de `red-gate`, y la tabla no lo enseña. Sin arreglar.
- El coste salía sin redondear y, con el juego entero, `--issue` salía con 2 y
  no con 4. Arreglados, con su test.
- Las suites heredaban `FACTORY_SIN_PUBLICAR` y `FACTORY_CHECK_CMD` de quien las
  lanza. Arreglado.
- `estado` en un ensayo no enseña «Para decidir». Sin arreglar.

## Invalidación

Medido en los cinco primeros juegos, con las carpetas de `opciones/` y sus issues
(umbrales propuestos al escribir esto: los fija el dueño):

- en tres o más el dueño decide sin mergear ningún borrador (contesta en la
  issue o la cierra) → construir no ahorra la respuesta, y el carril se retira;
- menos de la mitad de las opciones llegan a PR → el triaje llama construible a
  lo que no lo es;
- el borrador elegido necesita retoques antes del merge en más de la mitad → la
  tabla compara prototipos, no soluciones.
