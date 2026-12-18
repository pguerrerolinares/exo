---
name: plan
description: Usa cuando tienes una spec o requisitos para una tarea multi-paso, antes de tocar código. Produce un plan-contrato de tareas (ficheros, interfaces, tests con aserciones, sin cuerpos de código) para un ingeniero capaz que conoce la interfaz y el test.
---

# plan

El plan es un contrato: el conjunto de decisiones que el executor no puede
tomar solo. El lector es un ingeniero capaz que, con la interfaz y el test
delante, escribe el cuerpo. Guarda el plan en
`docs/superpowers/plans/YYYY-MM-DD-<feature-name>.md` (la preferencia del
usuario sobre ubicación gana).

## Antes de las tareas

- Scope check: si la spec cubre varios subsistemas independientes, sepáralos
  en planes distintos: cada uno produce software funcionando y testeable.
- Mapea la file structure antes de definir tareas: qué se crea o modifica y la
  responsabilidad de cada fichero. Límites claros; lo que cambia junto vive
  junto.
- Tarea = unidad con resultado verificable y su propio ciclo de test, digna
  del gate de un reviewer fresco. Diff esperado ≲ 400 líneas. Las triviales
  (setup, scaffolding, un rename) se pliegan en la tarea que las necesita.
- El wiring (registrar, exportar, conectar) va en una sola tarea por ola, no
  repartido: es lo que hace chocar a las tareas paralelas.

## Header y estructura de tarea

Header: Goal (1 frase), Architecture (2-3 frases), Tech Stack, `Spec: <ruta>`,
`## Cierre de ola` (comandos literales por stack: es la definición de «suite
completa»), `## Mutación` (opcional: solo si el proyecto enciende la
mutación, que va apagada por defecto; instrumento o `manual` por stack),
`## Recursos compartidos` y, si hace falta, `## Setup del worktree`
y Global Constraints con valores exactos copiados verbatim de la spec; toda
tarea los hereda. Opcional, `## Aceptación`: la receta para arrancar el
producto y los escenarios que debe cumplir, vistos por quien lo usa; si el
plan la trae, `exo:orchestrate` cierra con un evaluador que usa el producto
(su sección «Evaluador»). Sección "Olas" (abajo). Pointer "For agentic workers": la
skill de ejecución es `exo:orchestrate`.

Cada tarea, con encabezado literal `### Task N: <nombre>` (lo parsea
`orchestrate/scripts/task-brief`): `Files`, `Interfaces`, `Tests`,
`Verificación`, `Review Focus` y `Notas`. Formato parseable y plantilla en
`plan-template.md`.

## Qué contiene una tarea

Una tarea está hecha cuando el executor puede escribir una sola cosa
razonable a partir de ella. Inequívoca, no completa.

- **Tests:** nombre + aserción con los "valores" de la spec: constantes,
  literales, mensajes de error, nombres de campo/columna y códigos que fija.
  La aserción declara el fallo que caza ("falla si el descuento se aplica
  dos veces"); sin él es un ritual. Cada test se escribe y se ve fallar
  antes del código (`exo:tdd`). Un test entra en el plan solo si caza algo
  que la suite actual no caza; si no hay ninguno así, `Tests: ninguno`, sin
  motivo: no es una excepción que justificar. El executor ve fallar la
  `Verificación` antes del cambio y pasar después.
- **Código:** firma, fichero y valores. El executor escribe el cuerpo. El
  plan no lleva cuerpos de función ni snippets de implementación: solo
  firmas, valores y comandos. Un bloque de código en `Notas` solo vale si es
  texto literal que fija la spec. `Notas` lleva un algoritmo solo si firma y
  tests no lo determinan.
- **Verificación:** comando → output esperado. Obligatoria en toda tarea,
  con o sin tests: es lo que demuestra que la tarea funciona y, con `Tests:
  ninguno`, el único testigo. Verde es la suite entera del proyecto, no el
  fichero del test.
- **Otra tarea:** se referencia por su `Interfaces` (`@Task M`); no se repite
  su código.
- **Review Focus (por tarea):** ≤5 inputs o condiciones que la spec implica
  y nadie nombra, más probable primero, cada uno con su test en esa tarea.
  En una tarea con `Tests: ninguno` los ítems quedan «desprotegidos por
  decisión»: el reviewer los lista y el orquestador emite el Ruling.

Nunca: "TBD/TODO", "add error handling" o "handle edge cases" sin decir cuál,
"write tests for the above" sin nombre ni aserción, tipos o funciones que
ninguna tarea define.

## Olas

Sección del plan que agrupa tareas. Regla: dos tareas comparten ola si sus
`Files` son disjuntos y ninguna consume, directa o transitivamente, algo que
produce la otra. `orchestrate` ejecuta ola a ola.

## Modo libre

Cuando el plan nace de `exo:fabrica` sin Workflow (su «Carril grande sin
Workflow»), el header lleva `**Modo:** libre`: es el plan de `exo:fabrica`
cuando no se usa Workflow. Cambia esto (lo demás del contrato es igual):

- `**Spec:**` es opcional: la fuente es la petición del usuario más las tres
  secciones siguientes. No se escribe spec en prosa.
- `## Prior art`, obligatoria: un bullet por hallazgo de los scouts con su
  veredicto, `- <nombre o URL>: adoptar|forkear|inspirarse|ignorar — <por
  qué>`, o `- ninguno — <qué buscaste y dónde>`. Construir algo que ya existe
  en software libre lleva aquí su razón.
- `## Aceptación`, obligatoria: la receta para arrancar el producto y al
  menos cinco escenarios de uso de principio a fin (los que el deductivo
  añada con evidencia entran sin tope), un bullet cada uno
  (`- <historia>: <pasos> → se cumple si <lo observable en el producto en
  marcha>`), con los caminos feos (sin red, datos vacíos, entrada absurda) y
  al menos uno que solo pase si la apuesta funciona. Sin producto que usar:
  `n/a — <motivo>`. Ninguna tarea edita esta sección.
- `## Decisiones`: la apuesta de la versión con el resultado que la
  invalidaría, y un `Ruling: <decisión> — <porqué> — <coste si está mal>` por
  decisión tomada por el usuario (las de gusto, con la ruta de la nota que
  las apoya o «sin nota: lo mínimo y reversible»), y la línea `Simple:` (forma
  y razones válidas en `../brainstorm/SKILL.md` § Principios).
- `## Mutación` y `## Recursos compartidos` son opcionales: escríbelas solo
  si el stack no se autodetecta o si dos tareas comparten un recurso real.
  `## Cierre de ola` sigue siendo obligatoria (la corre `wave-close`).
- `Consumes: <firma> @Task M` con la firma exacta: es lo que permite
  construir la tarea en paralelo con la que consume (`task-brief
  --adelanta`).
- Lo que exige aprobación (`exo:fabrica` § «Pide aprobación antes de») va en
  `## Pendiente humano`, fuera de las tareas.
- Sin self-review ni confirmación del usuario: los sustituyen `task-dag
  --lint` en exit 0 y el ataque del deductivo (`../fabrica/agentes.md`), cuyos
  cambios con evidencia aplicas al plan. Después, handoff directo a
  `exo:orchestrate`. Tampoco se añade la línea `Plan: <min> min…`.

## Self-review y handoff

Flujo guiado (sin `**Modo:** libre`).


Checklist del autor, contra la spec (la review con ojos frescos es el consultor de abajo):
1. Cobertura: ¿cada requisito tiene tarea?
2. Placeholders: nada de lo anterior.
3. Tipos: nombres y firmas coinciden entre tareas.
4. Review Focus: por cada input o fallo que la spec implica, ¿hay tarea
   cuyos tests lo ejerciten? Los ≤5 más probables van en su `Review Focus`
   con su test; vacío = lo comprobaste y no hay, no que lo saltaste.
   Y al revés: por cada test del plan, ¿qué caza que la suite no cace ya? Si
   no sabes decirlo, quítalo.
5. Proporción: "un plan más largo que el código que describe ya es el
   código". Si dominan los bloques de código, sustituye cuerpos por firma +
   nombre de test + aserción y comprueba que cada tarea sigue siendo
   inequívoca.
6. Simple: ¿la spec trae la línea `Simple:` y el plan no construye más de lo
   que esa línea elige?

Si una decisión del plan depende de un hecho de plataforma sin verificar o
de una decisión de diseño sin consultar, consultor (`exo:consultor`) con
`../brainstorm/consultor-brief.md` antes de fijarla.

Fix inline. Antes de pedir confirmación corre
`../orchestrate/scripts/task-dag --lint <plan>`: exit 4 lista `fichero:línea —
falta X` (header sin `## Cierre de ola` con comando,
`## Recursos compartidos` o `**Spec:**` (en modo libre solo `## Cierre de
ola`, `## Prior art` y `## Aceptación`); tarea sin `**Tests:**` con ítem o
`ninguno`; tarea sin `**Verificación:**` con un comando entre backticks en su
línea o en un bullet suyo;
`TBD`/`TODO`/«handle edge cases»/«add error handling»).
Corrige hasta exit 0. Después, y antes de pedir confirmación, consultor fresco
(`exo:consultor`, `../brainstorm/consultor-brief.md`) contra la spec y el repo:
ejecuta las Verificaciones que no mutan y anota su resultado «antes»; el
checklist 1-6 sigue siendo tuyo. Tras el self-review, enlaza el plan guardado y pide al usuario que
lo revise y confirme que recoge lo que quiere; no hay implementación hasta esa
confirmación. Handoff único: `exo:orchestrate` (sin elección de modo de
ejecución). Al hacer el handoff, añade al header `Plan: <min> min, <turnos>
turnos, <KB>`.
