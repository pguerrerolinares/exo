# Fábrica siempre activa: triaje, cola y firma por lotes

Fecha: 2026-12-28. Origen: sesión de bizkaia-now que analizó 14 corridas
desatendidas de `scripts/factory-dispatch.sh`.

## Intención

Paul: «Para automatizar más, yo no tocaría el agente ni añadiría skills:
automatizaría la entrada y la salida» es lo que quiere atacar, y no quiere ser
«el cuello de botella». Hoy elige, lanza, revisa y mergea issue a issue.

**Éxito:** la fábrica construye sin que nadie la lance y Paul firma dos listas,
qué entra y qué sale, en menos de 10 minutos al día.

## Enfoques

- **Elegida por Paul (2026-12-28): la propuesta del consultor más triaje.** Un
  temporizador tira de la cola siempre; Paul firma lotes; un agente le trae las
  issues ya clasificadas. El consultor dejaba la clasificación a Paul.
- **Activa solo cuando Paul no usa el PC.** Descartada: una pieza frágil para
  proteger lo que ya protegen una corrida a la vez, la prioridad baja y el tope
  diario.
- **Servicio residente con cola propia.** Descartada: duplica en estado local lo
  que ya dicen las etiquetas y la carpeta de corridas.
- **Merge sin Paul desde el principio.** Aplazada, ver «Fuera».

`Simple: un timer que llama al despachador — deja fuera: triaje y resumen — no
basta porque: ninguna issue abierta de los dos repos lleva factory:ready, así
que el timer no tendría qué lanzar, y un límite de uso bloquea issues sanas
(visto en el código) — se complica cuando: más de la mitad de los ticks no
encuentran cola.`

## Qué se construye

Un script, `scripts/factory`, con estos subcomandos. Sin LLM salvo `triar` y,
en la segunda entrega, `auditar`.

| Orden | Qué hace |
|---|---|
| `factory estado` | La lista de la mañana (abajo). Solo lee |
| `factory firmar <repo> <n>...` | Pone `factory:ready` a esas issues. Es la firma de entrada |
| `factory parar [motivo]` / `factory seguir` | Crea o borra el fichero `STOP` |
| `factory tick` | Lo llama el temporizador. Una sola acción por tick |
| `factory triar <repo>` | Clasifica las issues sin clasificar. También lo llama `tick` |
| `factory instalar` / `desinstalar` | Pone o quita el timer de usuario |

**Configuración:** `~/.config/exo-factory/repos`, un `owner/repo` por línea.
Empieza con ai-news-platform y bizkaia-now. Los topes son variables con defecto.

### El tick

Cada 15 minutos, con `nice`, `ionice` y el lock que ya usa el despachador. En
orden, para en lo primero que haga:

1. Con `STOP`, sale.
2. Si lo declarado hoy (suma de `total_cost_usd` de corridas, triajes y
   auditorías) llega a `FACTORY_DAILY_USD` (15), sale.
3. Lanza el despachador en el primer repo que tenga una issue lista y hueco. Los
   repos se turnan: empieza por el que lleva más tiempo sin corrida.
4. Si ningún repo tenía nada que lanzar, tría el repo con issues sin clasificar,
   como mucho una vez cada 6 h por repo.

### Cambios en `factory-dispatch.sh`

- **Un fallo de infraestructura no bloquea la issue.** Hoy un límite de uso
  acaba en `factory:blocked` con un comentario público. Si `claude` termina con
  error y no dejó `bloqueada.txt` ni `resuelta.txt`, la issue vuelve a
  `factory:ready`, sin comentario, y el script sale con 3. El tiempo agotado
  sigue bloqueando: es de esa issue.
- **Salida 4: «no lancé nada»** (lock cogido, tope de PR, sin issues), hoy
  indistinguible de «PR abierto» (parte de #382). `desatendida.md` y la ayuda se
  actualizan en el mismo cambio.
- **El PR y los commits pasan por la búsqueda de secretos** antes del push
  (#374). ai-news-platform es público.

### Fusible

Tras una salida 2 o 3 del despachador, el tick escribe `STOP` con el motivo. Si
el motivo es el límite de uso (`api_error_status` 429 en `resultado.json`),
`STOP` caduca solo a las 5 h; con cualquier otro espera a `factory seguir`. Así
una avería cuesta como mucho una corrida.

### Triaje

Un `claude -p` en sonnet, con `--json-schema` y solo `Read`, `Grep` y `Glob`,
sobre un checkout de la rama principal. Sin credenciales de GitHub y con el
entorno vacío, como el agente. Recibe las issues del dueño sin clasificar y
devuelve por cada una:

- `apta`: efecto comprobable en local, sin decisión pendiente.
- `decision`: con la pregunta concreta que tiene que contestar Paul.
- `dispositivo`: hay que verlo en un móvil o en producción.
- `aparcada`: el texto dice que espera a algo.
- `resuelta`: el código actual ya no tiene el problema, con fichero y línea.

Más una frase de motivo y los ficheros que cree que toca. El resultado vive en
`~/.local/state/exo-factory/triaje/<repo>.json`, con el `updatedAt` de la issue:
si cambia, se clasifica otra vez. **No escribe en GitHub.**

El triaje propone y no lanza nunca: el agente corre con el usuario de Paul y sin
sandbox, y el filtro «la escribió el dueño» no distingue las que escribieron
agentes con su cuenta (134 de 137 en bizkaia-now desde el 14-12). La firma de
Paul es la única que decide qué se ejecuta en su máquina.

### `factory estado`

Por repo, en este orden y sin nada más:

1. **Para mergear:** PR de la fábrica con CI, tamaño, supresiones, «qué falta por
   ver» y la orden `tanda merge` ya montada con los que `tanda check` da por
   buenos.
2. **Te preguntan:** issues `decision` y `factory:blocked`, con su pregunta.
3. **Para firmar:** las `apta`, con la orden `factory firmar` montada. Las que
   comparten ficheros van marcadas.
4. **Averías:** `STOP` y su motivo, gasto de hoy, corridas muertas en
   `factory:running` y si el checkout de exo va por detrás de `origin/main`.

`tanda` corre sobre el espejo de la fábrica, no sobre los checkouts de Paul. El
espejo necesita un `HEAD` que resuelva: hoy no lo tiene y `tanda check` falla
(comprobado; con `HEAD` apuntando a la rama principal remota, funciona).

### Freno por trabajo pendiente

El tope de 3 PR abiertos por repo se queda. Las `factory:blocked` no lo ocupan,
pero salen en «Te preguntan».

## Segunda entrega

`factory auditar`: un `claude -p` por PR nuevo con `exo:audit`, veredicto en la
carpeta de la corrida y visible en `estado`. Informa, no firma. Va aparte porque
su coste está sin medir: se mide en los 5 primeros PR.

## Fuera, y cuándo entra

- **Merge sin Paul.** Solo ai-news-platform, con PR de hasta 150 líneas, CI en
  verde y sin supresiones, tras 20 PR seguidos en los que Paul y el auditor
  coincidan y sin ningún revert. Se le pide entonces; no se activa solo.
- Varias corridas a la vez, emulador o móvil, y repos de más de una persona.
- Aviso al móvil: `estado` se consulta. Entra si pasan dos días sin mirarlo y la
  cola se para por eso.

## Cómo se prueba

Los tests siguen `scripts/test-factory-dispatch.sh`: `gh`, `claude` y `exo`
falsos, sin red ni cuenta. Casos que tienen que fallar sin el cambio:

- error del agente → la issue vuelve a `ready`, sin comentario, salida 3;
- tras esa salida, el siguiente tick no lanza nada;
- `STOP` por límite de uso caduca; `STOP` manual no;
- el tope diario para; una salida 4 no salta el fusible;
- un secreto en el cuerpo, el diff o un mensaje de commit impide el push;
- el triaje no recibe credenciales ni escribe en GitHub, y una issue editada se
  clasifica de nuevo;
- `estado` no llama a ninguna orden de `gh` que escriba.

**En real, con Paul:** triaje del backlog, su firma de la primera lista y una
corrida por repo lanzada por el timer. No visto hasta entonces: el timer con una
corrida completa, y un límite de uso real.

## Coste diario

9–15 USD declarados, que salen de su plan y no de una factura; unas 600 llamadas
a `gh` para 3 repos; el triaje, sin medir con el backlog real (una prueba de dos
issues inventadas costó 0,05 USD). De Paul, menos de 10 minutos.

## Invalidación

Medido a los 10 días, con `estado` y las carpetas de corridas:

- más de la mitad de los ticks, sin contar los frenados por tope, sin ninguna
  issue lista → el problema es escribir issues, no lanzarlas;
- Paul corrige más de 1 de cada 5 clasificaciones → el triaje sobra;
- firmar le lleva más de 10 minutos al día → el lote no ahorra;
- menos de 7 de 10 aciertos en la primera tanda con bugs sin causa escrita, o
  más issues abiertas que cerradas → se para (criterio suyo del 27-12).
