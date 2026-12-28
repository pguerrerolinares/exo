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
  proteger lo que ya protegen una corrida a la vez, `nice` y el tope diario.
- **Servicio residente con cola propia.** Descartada: duplica en estado local lo
  que ya dicen las etiquetas y la carpeta de corridas.
- **Merge sin Paul desde el principio.** Aplazada, ver «Fuera».

`Simple: un timer que llama al despachador — deja fuera: triaje y resumen — no
basta porque: ninguna issue abierta de los dos repos lleva factory:ready, así
que el timer no tendría qué lanzar, y un límite de uso bloquea issues sanas
(visto en el código) — se complica cuando: hay cola firmada todos los días y una
corrida a la vez no la vacía.`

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

Cada 15 minutos (`OnCalendar=*:0/15`), con `nice`. No coge el lock: lo cogen el
despachador y el triaje, cada uno el mismo (si lo tuviera el tick, el
despachador se vería siempre ocupado). Los ticks solapados los impide systemd,
que no arranca un servicio que sigue corriendo. En orden:

1. Con `STOP` vigente, sale.
2. Si lo declarado hoy (corridas, triajes y auditorías) llega a
   `FACTORY_DAILY_USD` (15), sale. Una corrida sin `total_cost_usd` (tiempo
   agotado, interrumpida) cuenta como su presupuesto entero.
3. Llama al despachador repo a repo, en el orden de la configuración, con
   `FACTORY_BUDGET_USD=6` (lo más caro visto: 3,16), hasta la primera salida que
   no sea 4 ni 2. El tick no recalcula qué issue toca: eso solo lo sabe el
   despachador.
4. Si no se lanzó nada, tría un repo con issues sin clasificar, como mucho una vez
   cada 6 h por repo.

### Cambios en `factory-dispatch.sh`

| Qué pasa | Hoy | Con el cambio |
|---|---|---|
| El agente acaba con error (límite de uso, caída del servicio) | bloquea y comenta en público | vuelve a `factory:ready`, sin comentario, salida 3 |
| Se agota el presupuesto (`error_max_budget_usd`) o el tiempo | bloquea | bloquea: es de esa issue, y relanzarla repetiría el gasto |
| Llega una señal (apagado, `systemctl stop`) | bloquea y comenta | vuelve a `factory:ready`, sin comentario, salida 130 |
| No lanza nada (lock, tope de PR, sin issues) | salida 0 | salida 4 (parte de #382) |

- La unidad lleva `TimeoutStopSec=180`: con los 90 s por defecto, systemd puede
  matar al script antes de que devuelva la etiqueta.
- **Secretos antes del push (#374).** Las líneas añadidas del historial de la
  rama, los mensajes de commit, el título y el cuerpo del PR se vuelcan a un
  `.md` (lo único que lee `exo secrets`). Un hallazgo bloquea la issue con un
  motivo fijo y sin informe. Coste conocido: 3 de 40 PR ya mergeados en
  ai-news-platform habrían saltado, por URL con credenciales; en su historial las
  que llevan contraseña literal apuntan a `localhost` o a un host de prueba.
- `desatendida.md`, la ayuda del script y sus mensajes cambian a la vez.

### Fusible

Solo salta con la salida 3: el tick escribe `STOP` con el motivo y caduca a las
5 h, sea cual sea. Peor caso, unos cuatro arranques fallidos al día. Un `STOP`
puesto con `factory parar` no caduca.

La salida 2 (GitHub no contesta, la rama ya existe) no gasta cuota ni para la
fábrica: el tick sigue con el repo siguiente y `estado` enseña el último mensaje.

No se intenta reconocer el límite de uso: en las 14 corridas no hay ninguno y no
sabemos qué deja en `resultado.json`. El primero real se guarda y se decide.

### Triaje

Un `claude -p` en sonnet, con `--json-schema`, `--restricted` y solo `Read`,
`Grep` y `Glob`, sobre un checkout de la rama principal. `--restricted` es lo que
le impide leer fuera de ese checkout: sin él abrió un fichero ajeno (probado).
Coge el mismo lock que el despachador. Recibe las issues abiertas del dueño que no
tengan etiqueta `factory:*` ni PR, y devuelve por cada una:

- `apta`: efecto comprobable en local, sin decisión pendiente.
- `decision`: con la pregunta concreta que tiene que contestar Paul.
- `no-apta`: necesita un dispositivo o producción, o espera a algo.
- `resuelta`: el código actual ya no tiene el problema, con fichero y línea.

Más una frase de motivo. El resultado vive en
`~/.local/state/exo-factory/triaje/<repo>.json`, con un hash del título, el cuerpo
y los comentarios del dueño: si cambia, se clasifica otra vez. No se usa
`updatedAt`, que también cambiaría al etiquetar. **No escribe en GitHub.**

El triaje propone y no lanza nunca: el agente corre con el usuario de Paul y sin
sandbox, y el filtro «la escribió el dueño» casi no filtra: 134 de las 137 de
bizkaia-now desde el 14-12 llevan su cuenta, y muchas las escribieron agentes. La firma de
Paul es la única que decide qué se ejecuta en su máquina.

### `factory estado`

Por repo, en este orden y sin nada más:

1. **Para mergear:** PR de la fábrica con CI, tamaño, supresiones, «qué falta por
   ver» y la orden `tanda merge` ya montada con los que `tanda check` da por
   buenos.
2. **Te preguntan:** issues `decision` y `factory:blocked`, con su pregunta.
3. **Para firmar:** las `apta`, con la orden `factory firmar` montada. Debajo, en
   una línea cada una, las `no-apta` y las `resuelta`, por si se equivoca.
4. **Averías:** `STOP` y su motivo, gasto de hoy, el último error del despachador
   por repo, corridas muertas en `factory:running` y si el checkout de exo va por
   detrás de `origin/main`.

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

- error del agente o señal → la issue vuelve a `ready`, sin comentario (hoy el
  trap de salida la bloquearía); presupuesto agotado → bloqueada;
- tras esa salida, el siguiente tick no lanza nada;
- `STOP` del fusible caduca; el manual no; las salidas 2 y 4 no lo escriben;
- el tope diario para, y una corrida sin coste cuenta como su presupuesto;
- el despachador lanzado desde el tick no se encuentra el lock cogido;
- un secreto en el cuerpo, el diff o un mensaje de commit impide el push;
- el triaje va con `--restricted`, no escribe en GitHub, clasifica de nuevo una
  issue editada y no una que solo cambió de etiqueta;
- `estado` no llama a ninguna orden de `gh` que escriba.

**En real, con Paul:** triaje del backlog, su firma de la primera lista y una
corrida por repo lanzada por el timer. No visto hasta entonces: el timer con una
corrida completa, y un límite de uso real.

## Coste diario

Hasta 15 USD declarados (más lo que se pase la última corrida, 6 como mucho), que salen de su plan y no de una factura; unas 600 llamadas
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
