# Brief — issue 285: IDs de tarea alfanuméricos en task-dag y en el gate de ola

Repo: `<repo>`
(rama `claude/prueba-libre-pequeno-b8ef72`, base `ec54aca`). Carril pequeño, terreno código existente.

## Qué se construye y por qué

`plugins/exo/skills/orchestrate/scripts/task-brief` ya extrae tareas con ID
alfanumérico (`Task 6b`, `Task A1`, `Task 2.1`; port de upstream #2604), pero el
resto de la cadena sigue siendo numérica:

- `task-dag` recorta el ID con `match(s, /^[0-9]+/)`: `Task 6` y `Task 6b`
  colapsan a `6` («Task 6 duplicada» → DAG secuencial), `Task A1` no existe para
  el DAG ni para `--lint`, y `Consumes: … @Task 6b` se lee como `@Task 6`.
- El lookup de ola de `task-brief` limpia cada ola con `gsub(/[^0-9,]/, "", g)`
  y compara con `n`. Con `n=6b` no casa nunca, `k` queda vacío y **el gate
  «Ola K-1: cierre — verde» se salta en silencio**: el brief sale.

Se aplica la opción 1 de la issue (el arreglo, no el parche): `task-dag` reconoce
el mismo ID que `task-brief` y el lookup de ola compara IDs enteros.

## Diseño

Definición única de ID (la de `task-brief`): tras `Task` + espacios, el prefijo
más largo `[A-Za-z0-9]+(\.[A-Za-z0-9]+)*` que contenga al menos un dígito. Un
encabezado `## Task Overview` no es tarea.

1. `task-dag` (modo olas): encabezados y `@Task M` usan esa definición. Un ID
   solo-dígitos se normaliza como hoy (`+ 0`: `Task 01` ≡ `Task 1`) y sale en el
   JSON como número; cualquier otro sale como string JSON (`"6b"`, `"A1"`,
   `"2.1"`). `{"olas": [[1, "6b"], ["A1"]], …}`.
2. `task-dag --lint`: mismo reconocimiento de encabezado, y `tid` en los
   mensajes es el ID entero (`**Tests:** en Task 6b`).
3. `task-brief` (lookup de ola): quita solo `[`, `]`, `"` y espacios, y compara
   cada ID con `n` **forzando cadena** (`(ids[j] "") == (n "")`: en awk los
   campos de `split()` y las variables `-v` son strnum y `2.1 == 2.10` sería
   verdadero); si `n ~ /^[0-9]+$/` se normaliza antes igual que en el DAG
   (`01` → `1`) para no perder el caso que hoy funciona. «Solo-dígitos» se
   decide siempre con esa regex, nunca por coerción (deductivo, con prueba).
4. Doctrina que anuncia lo viejo: `plugins/exo/skills/plan/plan-template.md`
   («M entero», «N entero») y, si lo dice, la cabecera de `task-dag` y `olas.md`.
5. `plugins/exo/.claude-plugin/plugin.json` y `.claude-plugin/marketplace.json`:
   `version` 1.36.1 → 1.36.2 (regla dura del repo al tocar `plugins/exo/`).

## Ficheros previstos

- Modify: `plugins/exo/skills/orchestrate/scripts/task-dag`
- Modify: `plugins/exo/skills/orchestrate/scripts/task-brief`
- Modify: `plugins/exo/scripts/test-task-dag.sh` (+ fixtures nuevas en `plugins/exo/scripts/testdata/task-dag/`)
- Modify: `plugins/exo/scripts/test-task-brief.sh`
- Modify: `plugins/exo/skills/plan/plan-template.md`
- Modify: `plugins/exo/.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`

## Comando que demuestra que funciona

```
bash plugins/exo/scripts/test-task-dag.sh && bash plugins/exo/scripts/test-task-brief.sh && bash plugins/exo/scripts/test-sdd-close.sh
```

## Prior art (veredicto)

- `task-brief` líneas 75-92: la regex de ID y la comparación como cadena entera
  ya existen ahí → **reutilizar la definición tal cual** en `task-dag` (awk, sin
  dependencias nuevas).
- `sdd-workspace` (único otro consumidor del JSON): cuenta olas por `], [` y
  anchos tras quitar `[]" ` → ya tolera strings; **no se toca**.
- Upstream superpowers no tiene `task-dag` (es propio de exo): no hay nada que portar.

## Rulings

- Ruling: IDs solo-dígitos siguen saliendo como número JSON y los demás como
  string (array mixto) — así no cambia la salida de ningún plan que hoy
  funciona ni los tests/consumidores que comparan `[[1,2]]` — coste si está
  mal: un consumidor con tipos estrictos tendría que aceptar `number|string`;
  cambiarlo a todo-strings después es una línea pero rompe los 35 tests y a
  quien lea el JSON con jq esperando números.
- Ruling: no se porta a `task-dag` la regla de subtareas de `task-brief`
  (`#### Task 7a` bajo `### Task 7` se queda en el brief de la 7). Hoy ese plan
  ya degrada a secuencial («Task 7 duplicada»); tras el cambio degrada igual con
  otro motivo («Task 7a sin **Files:**») si la subtarea no trae Files — coste
  si está mal: un plan con subtareas sigue sin paralelizar y `7a` aparece como
  ola propia; va al informe como propuesta, no se arregla aquí.
- Ruling: los IDs distinguen mayúsculas (`6B` ≠ `6b`), como en `task-brief` —
  coste si está mal: un `@Task 6B` que apunta a `Task 6b` da «consume @Task 6B
  inexistente» y cae a secuencial con aviso (visible, no silencioso).
- Ruling: cierre en commit local, sin PR (límite de esta sesión de medición; el
  skill cierra en PR).

## Aceptación

Receta (todo desde la raíz del repo de arriba; el «producto» son dos CLIs bash):

```
DAG=plugins/exo/skills/orchestrate/scripts/task-dag
TB=$PWD/plugins/exo/skills/orchestrate/scripts/task-brief
```

`task-dag PLAN` imprime JSON en stdout. `task-brief PLAN ID` hay que correrlo
dentro de un repo git temporal (`d=$(mktemp -d); git -C $d init -q; cd $d`),
con el plan ahí; escribe el brief en `.superpowers/sdd/<plan>/task-<ID>-brief.md`
y el ledger del gate es `.superpowers/sdd/<plan>/progress.md`. Una línea de
cierre verde es literalmente `Ola 1: cierre — verde (1/1) @abc`.

Formato mínimo de una tarea en un plan:

```
### Task 6b: nombre

**Files:**
- Create: `ruta/unica.txt`

**Interfaces:**
- Consumes: algo() @Task 6
```

Escenarios:

1. **El caso de la issue.** Plan con `Task 6` y `Task 6b` (6b consume `@Task 6`).
   `task-dag` da `{"olas": [[6], ["6b"]], "avisos": []}` (sin «duplicada»).
   `task-brief plan 6b` sin ledger → exit 4 y mensaje que nombra la ola 1 y
   `wave-close`; no se escribe el brief.
2. **Gate verde.** Mismo plan, con `Ola 1: cierre — verde (1/1) @abc` en el
   ledger: `task-brief plan 6b` → exit 0 y el brief contiene solo la tarea 6b.
3. **Letras delante y puntos.** Plan con `Task A1`, `Task 2.1` (consume `@Task
   A1`) y `Task 2.2` (ficheros disjuntos, sin consumir): olas `[["A1","2.2"],["2.1"]]`
   en el orden que dé el script, JSON válido para `jq`, sin avisos.
4. **Prefijos que no deben casar.** Plan con `Task 1`, `Task 1.1` y `Task 10`
   en olas distintas: `task-brief plan 1` no queda sujeto al gate de la ola de
   `1.1` o `10`, y `task-brief plan 1.1` sí exige el cierre de su ola anterior.
5. **Debe fallar: consumo inexistente.** `Consumes: x @Task 6c` sin `Task 6c` →
   una tarea por ola y aviso `DAG: secuencial (Task … consume @Task 6c inexistente)`.
6. **Debe fallar: duplicado real.** Dos `### Task 6b` → `DAG: secuencial (Task 6b duplicada)`.
7. **Debe fallar: ciclo alfanumérico.** `6a` consume `@Task 6b` y `6b` consume
   `@Task 6a` → `{"olas": [], …"DAG: error (ciclo: …)"}` y `task-brief plan 6a` → exit 4.
8. **Debe fallar: tarea que no existe.** `task-brief plan 9z` → exit 3 «not found».
9. **Lint.** En un plan por lo demás válido para `--lint`, una `### Task A1` sin
   `**Tests:**` → exit 4 y `…: — falta **Tests:** en Task A1`. (Antes del cambio
   A1 era invisible para el lint.)
10. **Regresión numérica.** Un plan solo con IDs numéricos da exactamente la
    misma salida que antes (`[[1,2],[3]]`, números sin comillas), `Task 01`
    sigue equivaliendo a `1` en el DAG, `## Task Overview` no cuenta como tarea,
    y las tres suites del comando de arriba pasan enteras.
11. **Regresión del consumidor.** `sdd-workspace` sigue contando olas con IDs
    string: la suite `test-sdd-close.sh` verde y, a mano, `wave-close`/`close`
    no se rompen con un plan de IDs alfanuméricos (basta comprobar que el
    recuento de olas es el esperado).
12. **IDs numéricamente iguales y textualmente distintos.** Plan con `Task 2.10`
    (ola 1) y `Task 2.1` que consume `@Task 2.10` (ola 2), sin ledger:
    `task-dag` da `[["2.10"], ["2.1"]]` (con comillas, distintos, sin
    «duplicada»); `task-brief plan 2.1` → exit 4 nombrando la ola 1, sin brief;
    `task-brief plan 2.10` → exit 0. Igual con `Task 1e1` y `Task 10`: no colapsan.
13. **Ceros a la izquierda en el gate.** Plan con `Task 01` y `Task 02` (consume
    `@Task 01`): `task-brief plan 02` sin ledger → exit 4.
14. **`@Task` seguido de puntuación.** `Consumes: f() @Task 6b.` y
    `Consumes: g() (@Task 2.1),` resuelven a `6b` y `2.1`, sin «inexistente».
