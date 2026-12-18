# exo poda lo que acumula — design

**Fecha:** 2026-12-18 · **Modo:** fábrica (sin firmas; decisiones como `Ruling:`).
**Entrega:** dos PRs. PR 1, plugin (tests y comentarios normativos). PR 2,
engine (`check:` en reglas duras) más la propuesta en `exo:distill`.

## Problema

El plugin hace crecer tres cosas y nada las poda:

1. **Tests de relleno.** Tras el recorte de bizkaia-now#670 (borró el 84 % del
   código de test) los tests crecieron un 75 % (Python) y un 45 % (Kotlin) en
   16 días. PRs de fábrica llegan a 10:1 de test frente a producción (#705:
   1.673/157; #704: 764/76; #687: 511/54). `exo:tdd` pedía «un test por cada
   conducta nueva», y «Falla si…» ya se exigía y no frenó el 10:1.
2. **Reglas duras sin check.** 186 reglas en 26 notas, unas 4 con un check
   mecánico detrás. El tope (10 por nota) limita el número, no dice cuáles
   sobran.
3. **Comentarios normativos.** De 16 «nunca» clasificados en bizkaia-now, 6 ya
   tienen check, 6 son retóricos y 4 son invariantes sin check que solo cubre
   un test. Ninguno se convierte en tipo o assert.

Referencia externa: TestGen-LLM (Meta, FSE 2024, arXiv 2402.09171v1). Por
clase, el 75 % de los tests generados compila, el 57 % pasa de forma fiable y
el 25 % sube cobertura; se descarta todo test que no aporta cobertura, y aun
así un revisor rechazó uno que la subía porque no tenía aserción. Lo que
tomamos: el filtro es un instrumento, no una instrucción, y el instrumento
solo no basta. De pstack (`tdd`, `no-prose`, `no-comments`) sale «prefer no
new test over a bad test».

## Principio común

Los tres frentes funcionan igual:

1. un **instrumento determinista** lista las candidatas;
2. un **agente adjudica** cada una con un vocabulario cerrado;
3. lo que queda **sin adjudicar se cuenta**. Esa es la parte que no es prosa.

Todo empieza warn-only o informativo. Nada bloquea sin FP medido.

## Enfoques

Alcance por frente: **A** = solo instrumento que informa; **B** = instrumento
más adjudicación obligatoria sobre el diff; **C** = además barrer el stock
existente o bloquear.

| Frente | Elegido | Por qué | Descartado |
|---|---|---|---|
| Tests | **A**, con `delete-test` solo con evidencia | La proporción test:prod es un disparador barato; el veredicto exige delta-kill (mutación con y sin los tests nuevos). Sin evidencia de delta 0 nadie borra un test. | B (el reviewer juzga valor/basura a ojo): ya existía como «~10 tests valor/basura» sin consecuencia. C (borrar stock): bizkaia-now#670 ya lo hizo a mano y volvió a crecer; el problema es el flujo de entrada. |
| Comentarios | **B ampliado**: normativos añadidos **y borrados** del diff, sin stock | El caso peligroso es borrar un normativo sin check detrás; solo el diff lo ve. | A (solo listar): prosa. C (barrer el stock): de 16 clasificados ninguno se convierte en tipo o assert; no compensa. |
| Reglas | **Recuento informativo de todo el stock** más propuesta en `exo:distill` | El stock es pequeño (186) y contarlo es gratis; la decisión de sacar una regla es del humano en el distill. | Fecha de revisión: caducaría más del 60 % el mismo día y ninguna de las 9 retiradas cayó por antigüedad. Bloquear reglas `sin_check`: 182 de 186 lo están. |

## Frente 1 — tests (PR 1)

**Separar «ver fallar» de «commitear el test».**

- El RED sigue siendo obligatorio como **testigo**. Una reproducción efímera
  (script, el comando de `Verificación`) envuelta en `red-witness` vale.
- Lo que necesita justificación es que el test **se quede** en el repo: debe
  cazar algo que la suite actual no caza.
- En un bugfix el test se commitea siempre: el fallo ya se observó y la suite
  demostró que no lo cazaba.
- Dato: el 64 % de los executors (282/441, noviembre-diciembre,
  `~/.exo/state/reflex-log.jsonl`) ya entrega sin `red exit≠0`.

Cambios:

- `skills/tdd/SKILL.md`: description, regla central, «Bug fix» y checklist.
  Fuera «un test por cada conducta nueva»; dentro «prefer no new test over a
  bad test» con definición de test malo. La tabla de racionalizaciones **no
  se toca** (quitarla bajó la puntuación de 8/10 a 5/10).
- `skills/plan/`, `plan-template.md`, `task-dag --lint`: `Tests: ninguno` vale
  sin motivo; `**Verificación:**` con un comando entre backticks es
  obligatoria en toda tarea. Sin campo `caza:` (prosa en un campo).
- `scripts/red-gate.sh`: `RED: n/a` deja de ser abstención. Vale si el
  journal del agente tiene un testigo `red exit≠0` seguido de un `red
  exit=0` (la `Verificación` fallando antes y pasando después). Sigue
  LOG-ONLY.
- `review-package`, sección `## TESTS`: proporción de líneas añadidas de test
  frente a producción (`--numstat`, regex de test existente, y en `.rs` lo
  añadido desde el primer `#[cfg(test)]`), y número de tests añadidos
  (`#[test]`, `@Test`, `def test_`). Base de exo: p50 0,9, p75 2,1, p90 4,3.
  Por encima de **3:1 y más de 150 líneas de test** dispara el **delta-kill**:
  la mutación del diff con los tests de HEAD y con los tests en su estado de
  BASE. Delta 0 ⇒ candidato `delete-test` con la evidencia en el package.
  La proporción sola es disparador, nunca veredicto.
- `reviewer-prompt.md`, `implementer-prompt.md`: `delete-test` solo con
  evidencia de delta-kill y en ficheros que toca el diff; banda sin salida
  cerrada (abajo); la «Review final: ~10 tests valor/basura» se quita.

**Banda sin salida (regla del repo: intersección de gates).** `Tests:
ninguno` ∩ «cada superviviente es Important» ∩ «cada Review Focus tiene test
o Missing (Important)» = tarea que no puede aprobar. Estado nombrado:
**«desprotegido por decisión»**, informativo, con su propia sección en el
report del reviewer. El orquestador lo convierte en Ruling. Lo no declarado
también se cubre: una tarea con tests pero sin `red exit≠0` sigue saliendo
en `red-gate`, y una con `RED: n/a` sin contraste sale como
`na-sin-contraste`.

Segunda banda, hallada en la review del PR 1: `Tests: ninguno` ∩ «sin
contraste fallo→pase es Important» ∩ una `Verificación` que ya pasaba antes
del cambio (refactor, prosa) = fix loop sin salida. Estado nombrado: **`sin
testigo: <motivo>`**, declarado por el executor en su report; va a
«desprotegido por decisión» y el orquestador emite el Ruling. Solo es
Important que el report calle.

## Frente 2 — comentarios normativos (PR 1)

- `review-package`, sección `## NORMATIVOS`: líneas `+` y `-` del diff de
  producción que casan con el vocabulario normativo (nunca, jamás, siempre,
  never, always, must, do not, don't, no debe(n), prohibido, obligatorio).
  Cuenta cualquier línea, no solo las que llevan prefijo de comentario (los
  docstrings son el 37 % de los aciertos). Filtro de tests, no el de
  extensiones de mutación (que deja fuera `.kt`).
- El reviewer adjudica cada línea con un vocabulario cerrado:
  `impuesto: <file:line>` | `convertir: tipo|assert|lint` | `test` (solo si
  violarla es silencioso y caro: privacidad, pérdida de datos, escritura en
  prod) | `prosa: <motivo>` | `borrar`. Una línea sin adjudicar es un
  finding. Un normativo **borrado** sin `impuesto:` detrás es Important.
- `agents/executor.md`: el comentario de invariante cita su check o su motivo
  externo.
- La regla de «proporción de comentarios» del reviewer se quita: nadie la
  calculaba. Queda la del porqué.

## Frente 3 — reglas duras (PR 2)

- Sublínea opcional por regla, `  check: <ruta>` o `  check: juicio`. No
  cuenta para el tope, no se entrega y no va a `ignored_lines`.
- Tres estados: `puntero` (tiene check; el texto es mínimo y no copia
  literales del repo), `juicio` (sin check posible, declarado), `sin_check`.
- `exo rules --coverage` añade el recuento por nota y el total del stock.
  Sale 0. No se usa el nombre «caducada».
- `exo rules` en un repo avisa (warn-only) si la ruta de un `check:` no
  existe.
- `exo:distill` (paso 1c y `chequeos.md`): en notas al tope, lista las
  `sin_check` como candidatas a salir o a reducirse a puntero. Propone, no
  escribe.

## Eval de conducta

Patrón de `evals/libre-reviewer` (material congelado, clave, puntuador). Los
skills se prueban por la conducta del agente, nunca con grep.

1. `evals/poda-tests`: tarea de bizkaia-now#704 congelada, skills viejos
   contra nuevos. El puntuador lee proporción test:prod por `git diff
   --numstat`, número de tests añadidos y score de mutación. No lee prosa.
2. `evals/poda-normativos`: un diff con 3 normativos añadidos (uno ya
   impuesto por un test del diff, uno de privacidad sin check, uno retórico)
   y 1 borrado. Clave = adjudicación esperada. Corre con la sección y sin
   ella.

Estado a 2026-12-18:

- `poda-normativos` corrió (sonnet, 2 por brazo): 4/4 adjudicadas y 4/4
  correctas en los cuatro. Los brazos empatan: con un diff de 30 líneas el
  prompt basta y la sección no se distingue. Queda medido que el vocabulario
  se usa; cuánto aporta la sección en un diff grande, no.
- `poda-tests` **no corrió**. Está preparado y probado en seco.

## Invalidación (pre-registrada)

- Si en bizkaia-now #705, #704 y #687 los tests nuevos suben la mutación ≥15
  puntos en 2 de 3, no eran relleno y la señal de proporción es falsa alarma.
- Si en el eval de tests la proporción mediana no baja de 2:1, o baja pero la
  mutación cae más de 10 puntos, el mecanismo no sirve.
- Si el reviewer adjudica menos del 80 % de las líneas `## NORMATIVOS`, el
  mecanismo sigue siendo prosa. Si la mediana de líneas listadas por package
  supera 5, es ruido.
- Reglas: si al muestrear 30 reglas ≥30 % tienen un check nombrable, o si de
  las próximas 5 retiradas ≥3 las habría cazado una fecha, se reconsidera la
  fecha.

## Rulings

- Ruling: `Tests: n/a — <motivo>` sigue aceptándose como sinónimo de `Tests:
  ninguno` — hay planes vivos con esa forma — si está mal, se quita en una
  línea del lint.
- Ruling: en el delta-kill, «sin los tests nuevos» = ficheros de test del
  diff en su estado de BASE (añadidos fuera, modificados y borrados
  restaurados), en el worktree temporal de la mutación — es la única
  definición que no exige partir ficheros — coste: los tests inline (`mod
  tests` de Rust) no se pueden separar y el delta-kill sale «no disponible»
  para ellos.
- Ruling: delta-kill de conjunto para todas las herramientas (score agregado
  con y sin), no matriz por test — mutmut 2.x no la da y cargo-mutants solo
  con parseo de logs — coste: un delta > 0 no dice qué tests concretos
  sobran.
- Ruling: «producción» en la proporción = todo fichero no-test del diff;
  `## NORMATIVOS` además excluye prosa (`.md`, `.mdx`, `.txt`, `.rst`,
  `.adoc`) y config (`.yml`, `.yaml`, `.json`, `.lock`) — en exo los skills son `.md` llenos de «nunca» y cada package
  superaría el umbral de ruido — coste: un normativo en un skill no se lista.
- Ruling: una línea normativa que aparece idéntica como `+` y como `-`
  (movida o reindentada) no se lista — evita falsos «borrado» — coste: un
  normativo movido a otro fichero no se revisa.
- Ruling: `missing_checks` de `exo rules` se calcula en la CLI, no en el
  hook — el hook tiene plazo y no debe hacer más trabajo de git.
- Ruling: sin subagente deductivo aparte — el diseño ya pasó por tres
  consultores, uno por frente — coste: las premisas de plataforma nuevas
  (journal de `red-witness`, flags de git) se verifican con tests.

## No verificado

- La matriz de mutación por test de pitest y stryker.
- mutmut no está instalado en la máquina de desarrollo: la mutación de Python
  sale «no disponible» y el delta-kill de Python solo se ha probado con un
  mutmut falso en el test del script.
