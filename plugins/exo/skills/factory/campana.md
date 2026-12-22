# Campaña con Workflow

Recorrido de `exo:factory` para producto nuevo y grande, o cuando el usuario
pide campaña. Entrega versiones que funcionan cuando alguien las usa:
ambición en la apuesta, la construcción mínima que la prueba; decide rápido,
y si una versión no sirve, tírala y reconstrúyela desde el plan. El código es desechable; lo
que dura es la idea, los escenarios, los guiones y lo aprendido.

«Qué decides tú» y «Pide aprobación antes de» son los de `SKILL.md`; no se
repiten aquí. Las decisiones del usuario-querría-conocer van en una línea a
`.fabrica/notas.md`: `Decisión: <qué> — <por qué> — <qué cuesta si está mal>`.
Para las de gusto, busca antes `exo search "<tema>"` y cita la nota; sin nota,
lo mínimo y reversible. El cierre sigue `## Cierre` de `SKILL.md`.

## El bucle

Una vuelta por versión. Por defecto UNA versión por invocación; varias solo en
repo personal o con `merge: auto` en `.fabrica/config.md`, o las que el
usuario diga.

1. **Sitúate.** Lee `.fabrica/config.md` si existe (opcional: `merge: auto|pr`,
   `push: no|si`, límites del repo), `.fabrica/notas.md`, `.fabrica/arreglos.md`
   y los tags `fabrica/v*`. Entra en un worktree nuevo (`EnterWorktree`, nombre
   `fabrica-vN`) y comprueba que parte de la punta local de la rama principal
   (`git merge --ff-only <principal>`): los worktrees nacen del remoto y la
   versión anterior solo está mergeada en local. Comprueba también el sentido
   contrario: `git fetch` y, si `git merge-base --is-ancestor origin/<principal>
   HEAD` falla, mezcla `origin/<principal>` en la rama, pero solo si la versión
   aún no tiene plan. Lo tiene si esto lista algo:

   ```
   git log --full-history --no-merges --oneline HEAD --not <principal> origin/<principal> -- :/.fabrica/plan-vN.json
   ```

   (Sin remoto, quita `origin/<principal>` de este comando y de la receta del
   paso 4: un error no es una lista vacía.)

   Con plan, la principal no se mezcla hasta el PR (paso 5): lo que trae cuenta
   como congelado tocado y tumba los escenarios que miden el diff de la versión.
   Si ya está mezclada, sácala antes de relanzar (receta al final del paso 4).
   Si la versión necesita algo que acaba de entrar en la principal, tira la rama
   y replanifica desde ella. La primera vez, copia los dos
   scripts de `workflows/` a tu scratchpad (Workflow rechaza un `scriptPath`
   dentro del directorio del plugin) y sella la versión. `P` es el directorio
   base que el Skill invocado te dio, nunca uno sacado de `ls` sobre la caché
   de plugins: con varias versiones instaladas, mezclarlas es correr una que
   nadie probó.

   ```
   P=<directorio base de este skill>; S=<tu scratchpad>
   cp "$P"/workflows/plan.js "$P"/workflows/build.js "$S"/
   V=$(jq -r .version "$P"/../../.claude-plugin/plugin.json)
   SELLO="skill exo $V plan.js:$(sha256sum "$S"/plan.js | cut -c1-8) build.js:$(sha256sum "$S"/build.js | cut -c1-8)"
   ```

   Anota `$SELLO` en `.fabrica/notas.md` y pásalo como `skill` a los dos
   Workflows: lo devuelven en su resultado.
2. **Planifica.** Workflow con `scriptPath` = tu copia de `plan.js` y
   `args: {idea, estado, notas, caro, skill}`, siempre como objeto. `estado` es un
   párrafo tuyo sobre lo que ya existe; `notas`, lo aprendido que venga al
   caso; `caro: true` solo si la versión se juega algo difícil de deshacer. El
   plan vuelve ya cerrado: los cambios del deductivo que traen evidencia están
   aplicados.
3. **Guarda sin reescribir.** El resultado está en el fichero de salida que
   nombra la notificación; sácalo con `jq`, no lo copies a mano:

   ```
   jq '(.result // .) | if type=="string" then fromjson else . end'
   ```

   `.plan` a `.fabrica/plan-vN.json`, commiteado (de ese commit depende el paso
   1), `.escenarios` a
   `~/.fabrica/<repo>/escenarios-vN.json` (`<repo>` es el nombre del
   directorio raíz del repo; créalo con `mkdir -p`; queda fuera del repo:
   quien construye no los ve ni los edita). Lee `.contraste`: `sin_aplicar` son sospechas sin
   evidencia; anota las que importen y sigue. Anota también
   `contraste.mas_simple` en `.fabrica/notas.md` para el informe: no cambia el
   plan, no se re-planifica.
4. **Construye, evalúa y arregla.** Workflow con tu copia de `build.js` y
   `args: {plan, escenarios, guiones, rama, base, skill}` más todo `.build`
   (`tareas`, `ids`, `congelados`, `verificacion`, `visual`) tal como viene: las dos
   rutas absolutas de antes, `guiones` = `~/.fabrica/<repo>/guiones-vN`
   (absoluta), la rama del worktree, `base` = `git rev-parse HEAD` antes de
   lanzar (contra él se miran los congelados) y el sello. El script
   construye por olas y corre dentro el bucle evaluar → arreglar, hasta cuatro
   evaluaciones. No arregles ni evalúes con agentes sueltos: si tocas algo
   después, o la evaluación se corta con fallos que quieres seguir, relanza
   `build.js` sin `tareas` y con `continuar` = el `continuar` que devolvió,
   entero: lleva los hallazgos que siguen bloqueando. Reanuda repitiendo
   guiones, que es barato.

   Si lo que se corta es la construcción (`motivo: construcción incompleta`),
   el script para en esa ola y no evalúa: `pasan` vale `null`, que es «nadie
   lo evaluó», no un cero. Lo mismo si muere el evaluador. Mira `corte`:
   - `reanudable: true`: murió un agente (cuota, facturación). Relanza con los
     mismos `args` y `resumeFromRunId`: lo terminado sale de la caché. Solo
     vale en la misma sesión; desde otra, sigue el punto siguiente.
   - En los demás casos: arregla la causa, integra a mano las ramas de
     `sin_integrar` y relanza, sin `resumeFromRunId` (la caché repetiría el
     bloqueo), con `tareas` = las `pendientes` de `.build` y `continuar` = el
     que devolvió. Sin `pendientes`, va sin `tareas`. Si dejas una tarea
     fuera, quítala de `tareas` y anótalo.

   Si `corte` dice «mezcla de fuera de la versión», alguien mezcló la principal
   con el plan ya hecho. Devolver los ficheros con otro commit, o con `git
   revert`, le quitaría esos cambios a la principal al mergear: rehaz la rama
   desde el plan solo con los commits de la versión (un `git rebase --onto`
   puede perder el plan si la mezcla entró por una tarea):

   ```
   PLAN=$(git log --full-history --no-merges --diff-filter=AM --format=%H HEAD --not <principal> origin/<principal> -- :/.fabrica/plan-vN.json | tail -1)
   PUNTA=archivo/<rama>-$(git rev-parse --short HEAD)
   git branch -f "$PUNTA" && git reset --keep "$PLAN" &&
     git cherry-pick $(git rev-list --reverse --topo-order --no-merges "$PLAN..$PUNTA" --not <principal> origin/<principal>)
   echo "base: $PLAN"
   ```

   Los conflictos que resolvió una integración hay que resolverlos otra vez; si
   para en un commit que queda vacío (el que devolvía un congelado), `git
   cherry-pick --skip`. Relanza con `continuar` sin `desde` ni `congelados` y con
   el plan como base, que la de antes puede llevar la mezcla dentro (`jq
   'del(.desde, .congelados) | .base = "<sha que imprimió la receta>"'`; `$PLAN`
   no sobrevive a otra llamada de Bash): se evalúa entera otra vez.
5. **Decide.** `pasan/total` no se compara entre versiones: los escenarios
   cambian. La regla es `mergeable`: arranca, sin hallazgos abiertos de
   pérdida de datos, seguridad, regresión ni roto, evaluado limpio, sin
   congelados tocados y con los checks de `verificacion` en verde. Un check
   que también sale rojo en la base de la principal no bloquea: va en
   `checks_rojos_en_base` y al informe. Si `corte` dice «congelados en
   conflicto», la versión pide cambiar algo que el plan congeló: no relances,
   decide si el congelado se libera (y anótalo) o se quita lo que lo exige. Sigue `## Cierre` de
   `SKILL.md`:
   - `mergeable` y `git rev-parse HEAD` = `commit_evaluado`. Con `merge: pr`
     (por defecto): abre el PR con `pasan/total` y los fallos abiertos, y no
     etiquetes hasta que se mergee; el tag `fabrica/vN` va después sobre ese
     commit. Solo si choca con la principal (en el PR, o al mergear tú con
     `merge: auto`), mézclala ahora: corre `verificacion` y los guiones sobre la
     mezcla, arregla ahí lo que salga rojo, no relances `build.js`, y di en el PR o
     en el tag que es posterior al commit evaluado. Si chocan `.fabrica/notas.md` o
     `.fabrica/arreglos.md` de dos campañas, se quedan las dos partes: solo
     crecen. Con `merge: auto` o en repo personal: mergea a la principal y
     etiqueta `fabrica/vN` sobre ese commit exacto (si chocó, sobre la mezcla), con `pasan/total` y los
     fallos abiertos en el mensaje del tag. Nunca push sin `push: si`. Después
     del tag copia los guiones en verde a `e2e/fabrica/vN/` y commitea: son la
     regresión de la versión siguiente.
   - No `mergeable`, o pasa menos de la mitad: un relanzamiento del bucle. Si
     sigue igual, tira la rama y reconstruye la versión desde el plan con lo
     aprendido. Dos reconstrucciones fallidas seguidas cierran la campaña con
     informe.
6. **Aprende y sigue.** Añade a `.fabrica/notas.md` qué funcionó, qué falló y
   por qué, las decisiones, y `replay.guiones_fragiles` sobre `replay.rojos`.
   Los `fallos` y `hallazgos` que quedan abiertos son la primera tarea de la
   versión siguiente: pásalos en `estado`. Elige tú la siguiente apuesta, la más
   pequeña que prueba algo nuevo, y vuelve al paso 2.

Mientras un Workflow corre no hagas polling ni programes despertares: la
notificación de fin te reinvoca. Aprovecha para lo que no dependa de él.

Si Workflow no arranca o los ejecutores no reciben el contexto del repo:
sigue por «Carril grande sin Workflow» de `SKILL.md` con lo aprendido, evalúa
con un subagente aparte usando el prompt de evaluador de `workflows/build.js`
y anótalo en las notas.

## Por qué cada pieza

- **El divergente no ve ningún plan** y el **deductivo entrega una prueba, no
  una opinión**: originaron y corrigieron las tres apuestas de la primera
  campaña. El deductivo pasa sus propias reglas por sus contraejemplos,
  porque el script aplica sus cambios sin que nadie los revise.
- **Los escenarios y guiones viven fuera del repo.** Quien construye no los ve
  ni los edita; el evaluador es la única señal de que la versión funciona.
  Tests en verde no cuentan: 264 pasaban con un campo que ignoraba el
  teclado, porque `fill()` no teclea.
- **Puntuación y hallazgos van separados.** Un escenario pasa si se observó lo
  escrito; lo demás es un hallazgo con gravedad, y todos vuelven acumulados.
- **Evaluar entero solo una vez.** Una evaluación fresca cuesta 13-23 min
  aunque el arreglo dure uno; las siguientes repiten guiones y miran a mano
  solo lo que el arreglo tocó.
- **Lo que reincide se rediseña.** Un escenario que vuelve a caer tras darse
  por arreglado no recibe otro parche: se enuncia el invariante y se
  garantiza en un solo sitio. Queda en `.fabrica/arreglos.md`, que es la
  memoria de quien arregla después y de las versiones siguientes.
- **La bitácora crece, los congelados no se mueven.** `.fabrica/arreglos.md`
  nunca es congelado: cada arreglo escribe en él, y declararlo congelado
  gastó una ronda entera de la v6 de ui-flows en revertirlo. Quien construye
  y quien arregla reciben la lista de congelados desde el principio, y un
  congelado que sigue tocado tras pedir que se devuelva corta la campaña en
  vez de iterar.
- **«roto» bloquea.** Con solo pérdida de datos, seguridad y regresión
  bloqueando, una campaña salió 15/15 y mergeable con tres hallazgos rotos
  que nadie volvió a reproducir.
- **Los checks del repo al cierre.** El evaluador usa el producto y no ve un
  lint rojo ni una suite que no llegó a correr (dependencias ausentes, caché
  de Gradle): se cerró en verde con `ruff` en rojo.
- **Sin caps de dispatches ni registro de cada dispatch.** Se midió que no
  aportaban y frenaban.

## Apuestas sin medir

Si una se cumple al revés, cambia el mecanismo y anótalo; no lo sostengas por
inercia.

- *Repetir guiones es fiable.* La invalida un guion en verde con el escenario
  roto al usarlo a mano, o que más de un tercio de `replay.rojos` sean
  `guiones_fragiles`. Entonces lanza con `replay: false` (evaluación fresca en
  cada ronda).
- *Escribir guiones no encarece la primera evaluación.* La invalida que pase
  de ~25 min de forma sostenida. Entonces pide guion solo para los
  escenarios que fallan.
- *Los guiones heredados en `e2e/fabrica/` cazan regresiones.* Los invalida
  que caigan más veces por cambios queridos que por roturas. Entonces borra el
  directorio.
- *El rediseño converge.* Lo invalida un corte «ni rediseñando bajan los
  pendientes» en dos versiones. Entonces el invariante es del plan, no del
  arreglo: replanifica.

## Al terminar

Un solo mensaje al usuario: versiones con su tag, su commit y su
`pasan/total`; fallos y hallazgos que quedan abiertos; las decisiones de
`.fabrica/notas.md` ordenadas por lo que cuesta equivocarse (si se eligió algo
mayor que la versión simple, `Ruling: elegí X sobre Y — no basta porque… —
coste si está mal`, el primero si es puerta de un sentido; si se eligió la
simple, una línea; el `mas_simple` del deductivo va al mismo sitio); lo aparcado
esperando su aprobación (incluido el push); y qué has visto correr y qué no.
Lo roto fuera del alcance de la idea va a una issue del repo.
