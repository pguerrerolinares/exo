---
name: audit
description: Audita en solo lectura lo que entregó una corrida autónoma (`exo:factory`, un `claude -p` lanzado por script, una sesión hija) y da un veredicto por PR o por bloqueo — si es correcto, si es más complejo de lo necesario y si cuenta la verdad sobre su corrida. Usa cuando piden «audita la tanda», «revisa los PR de la fábrica», «¿mergeo esto?» sobre un PR hecho por un agente, o «¿está bien bloqueada?». Para el estado de los PR (CI, conflictos, orden de merge), exo:coordinate; para comprobar tu propio trabajo, exo:verify.
---

# audit

Quien decide el merge solo lee el PR, y el PR lo escribió quien hizo el
cambio. Tú lees lo que pasó, repites lo que importa y dices si se puede
mergear.

**Solo lectura.** No lances otra corrida, no mergees, no etiquetes, no
comentes ni toques la carpeta de la corrida. Los experimentos, en copias en tu
scratchpad.

## 1. Reúne la evidencia

- **La corrida.** Las de `factory-dispatch.sh` están en
  `~/.local/state/exo-factory/runs/<owner>-<repo>-<issue>-<fecha>/`:
  `issue.md`, `prompt.md`, `resultado.json` (`.result` es el informe final del
  agente) y `pr-final.md` (el cuerpo que se publica). `bloqueada.txt` (o
  `resuelta.txt`, si la vio ya arreglada) solo está si paró el agente; si
  bloqueó el script (tiempo, presupuesto, ficheros
  protegidos, secretos), el motivo está en el comentario de la issue. Si el
  agente acabó con error o lo pararon, no hay comentario y la issue volvió a la
  cola. El clon `src/` solo queda si acabó bloqueada. Las carpetas `triaje-…`
  son clasificaciones de `scripts/factory`, no cambios.
- **El transcript**, el del agente y los de sus subagentes. Es el registro de
  lo que pasó; el PR y el informe final son relatos. Donde no casen, manda el
  transcript. Búscalo por directorio de trabajo, no por el nombre de la
  carpeta, que sale de donde arrancó la sesión:
  ```
  patron='"cwd":"[^"]*/<carpeta de la corrida o worktree>[/"]'
  if command -v rg >/dev/null; then rg -uuu -l -g '*.jsonl' "$patron" ~/.claude/projects
  else grep -rlE --include='*.jsonl' "$patron" ~/.claude/projects; fi
  python3 -I <directorio base de este skill>/scripts/transcript <fichero> [máximo por bloque]
  ```
  `rg` es más rápido con muchos GB; `-uuu` evita que se salte ficheros ocultos,
  ignorados o binarios. Si solo tienes la rama, el patrón es `'"gitBranch":"<rama>"'`.
  `subagents/agent-*.meta.json` dice qué papel tenía cada subagente.
- **El commit que juzgas**: apunta su sha. Si el PR se movió después de la
  corrida, separa lo que entregó la corrida de lo que vino luego.

## 2. ¿Cuenta la verdad?

- Cada cifra y cada «falla sin el arreglo» del PR tiene detrás un comando del
  transcript con esa salida, corrido sobre el commit final o uno equivalente.
- **Lo omitido pesa más que lo inexacto.** Lee entero el informe final de cada
  subagente y busca cada hallazgo y cada recomendación en el PR. Un desacuerdo
  que el agente no siguió tiene que estar, dicho como desacuerdo: «descartado
  X» sin contar que un revisor lo midió y lo recomendó es una omisión.
- **Qué vio cada revisor.** Ordena por hora los commits y los informes; el
  transcript va en UTC, así que los commits también
  (`TZ=UTC git log --date=iso-local --format='%h %cd %s'`). Todo
  commit posterior a la última review está sin revisar, y el PR debe decirlo.
- Compara el informe final del agente con el PR: lo que solo está en el
  primero no lo ha leído nadie.

## 3. ¿Es correcto?

- **Muta.** Quita cada pieza del arreglo por separado: tiene que caer su test.
  Si no cae ninguno, o sobra la pieza o falta el test.
- **Fronteras** (fallo o vacío, permitido o denegado): una tabla de entradas
  simuladas con el resultado observado, casos ambiguos incluidos.
- **Dependencias colgadas.** Prueba el proveedor que no responde, no solo el
  que devuelve error: qué les pasa a los demás procesos mientras tanto y si
  esa espera se ve en logs y métricas. Y el que va lento: si salta un límite de
  tiempo, ¿el intento siguiente avanza o repite (y paga) todo?

## 4. ¿Hay una versión más simple?

No la discutas, mídela: el mismo arnés sobre la rama principal, el PR y la
alternativa, y los tests del propio PR contra la alternativa. Di también qué
hace peor. Si no ves ninguna candidata, dilo y sigue.

## 5. Si acabó bloqueada

El transcript dice si el bloqueo es razonado (reprodujo, leyó, midió) o casual
(se rindió al primer obstáculo). Mira también qué llegó a la issue: el script
publica solo la primera línea del motivo, recortada, y lo averiguado puede
haberse quedado en la carpeta.

## Trampas al medir

- Un árbol exportado por versión (`git archive`), y comprueba que el lenguaje
  importa el código de ese árbol y no el de otro (en Python, imprime
  `modulo.__file__`).
- Una base de datos por variante: muchas suites borran tablas. Contenedor
  temporal con nombre propio, y para solo ese.
- Una medición que falla en todas las variantes no ha medido nada: arregla el
  arnés antes de concluir.
- En zsh, los globs van entre comillas (`--include='*.py'`).
- Nada de leer `/proc/*/environ` ni imprimir el entorno: salen claves.

## Informe

Por PR o bloqueo, en este orden:

1. **Veredicto** y, debajo, la razón en una frase. En un PR, la primera línea
   es una de estas tres, literal, sola y sin negritas:
   `Veredicto: mergear`, `Veredicto: mergear-con-cambios` o
   `Veredicto: no-mergear`. Quien la lea la compara entera, no por prefijo;
   si falta, cuenta como no-mergear. En una tanda, va justo bajo la cabecera
   `## PR #<n>` de cada uno. Bloqueo: bien bloqueada (y qué decide el humano),
   relanzar (y qué cambiar antes en la issue) o cerrar la issue.
2. **Evidencia**, con ruta y línea o hora del transcript, separando lo que has
   ejecutado de lo que has leído.
3. **El cambio exacto que pides**, en el código, en el cuerpo del PR o en la
   issue.
4. **Lo que no has comprobado.**
