# Plantilla de plan

**Cuándo usar:** al escribir el plan completo, para el header y el formato de
cada tarea. Destilado de `writing-plans/SKILL.md` (superpowers 6.4.2, MIT ©
2025 Jesse Vincent). Ningún bloque de código es obligatorio.

## Header

```markdown
# Plan: [feature]

> For agentic workers: ejecución con `exo:orchestrate`.

**Goal:** [una frase]

**Architecture:** [2-3 frases]

**Tech Stack:** [tecnologías/librerías clave]

**Spec:** `docs/superpowers/specs/<fichero>.md`

**Global Constraints:**
- [requisito project-wide, valores exactos verbatim de la spec, una línea
  cada uno; toda tarea los hereda]

## Setup del worktree

[Comandos literales que deja un worktree recién creado listo para correr
tests (instalar dependencias, generar código). Omite la sección si no hace
falta nada.]

## Cierre de ola

[Comandos literales, uno por stack, que componen la «suite completa» de
este repo: unit, generadores, e2e. Lo que no esté aquí no se corre al cerrar
una ola.]
- `comando stack 1` → verde = [qué output]
- `comando e2e` → verde = [qué output]

## Mutación

[Opcional: la mutación va apagada por defecto (`EXO_MUTATION=1` la enciende) y
esta sección solo cuenta encendida. Instrumento de mutación por directorio, para
lo que `review-package` no autodetecta (cargo-mutants, mutmut 2.x, stryker). Un comando que imprime
`cazados/total` en su última línea, o `manual` si el stack no tiene
instrumento: entonces el executor declara la tabla de mutación manual en su
report. Si todo se autodetecta, escribe `manual`.]
- `android`: `./scripts/pitest-diff.sh`
- `web`: manual

## Excluir de la review

[Pathspecs que `review-package` quita del stat y del diff (generados,
binarios, lockfiles). Sin `/`, cruzan directorios (`*.png` = cualquier png).
Lo excluido sale listado en la cabecera del package. Omite si no hay.]
- `*.png`
- `app/src/generated/**`

## Recursos compartidos

[Locks, puertos, dispositivos, BD destructiva, config git: qué es
compartido entre worktrees y qué tarea lo toca. «ninguno» si no hay.]

## Olas

[Orientativa: las olas reales las calcula `orchestrate/scripts/task-dag` desde
`Files` e `Interfaces`; si difieren, manda `task-dag`.]

- Ola 1, en paralelo: T1, T2. [por qué son independientes]
- Ola 2: T3 (wiring), consume T1-T2.
```

## Tarea

```markdown
### Task N: [Nombre del componente]

**Files:**
- Create: `path/exacto/nuevo.ext`
- Modify: `path/exacto/existente.ext`
- Test: `path/exacto/al/test.ext`

**Interfaces:**
- Consumes: `firma exacta` @Task M
- Produces: `nombre(param: Tipo) -> Retorno`

**Tests:** (solo los que cazan algo que la suite actual no caza; cada uno se
escribe y se ve fallar antes del código, `exo:tdd`. Si no hay ninguno así:
`**Tests:** ninguno`, sin motivo)
- `nombre_del_test`: `entrada` da `salida exacta de la spec`. Falla si
  [el fallo concreto que caza].

**Verificación:** `comando` → output esperado (obligatoria siempre; verde =
suite entera del proyecto. Con `Tests: ninguno` es el testigo: falla antes
del cambio y pasa después)

**Review Focus:**
- [≤5 inputs o fallos que la spec implica y nadie nombra, más probable
  primero; cada uno con su test arriba.]

**Notas:** [solo un algoritmo que firma y tests no determinan, o copy exacto
que fija la spec. Si no hay, omite el campo.]
```

## Formato parseable (lo lee `task-dag`)

- `**Files:**` e `**Interfaces:**` son líneas propias, con sub-bullets `- `.
- Files: `Create|Modify|Test: <path>`, un path por bullet, entre backticks.
- Interfaces: `Produces: <firma>` y `Consumes: <firma> @Task M`, un bullet
  por firma; M es el ID de otra tarea, obligatorio en Consumes.
- Mutación: `` - `<dir>`: `<comando>` `` o `` - `<dir>`: manual ``; `<dir>`
  relativo a la raíz, `.` = raíz (toma cualquier extensión: acompáñalo de
  `EXO_MUTATION_EXCLUDE`). Una línea mal formada sale como aviso en el package.
- El encabezado es `### Task N: <nombre>`; `task-brief` extrae por él. N es
  letras y dígitos, con puntos opcionales y al menos un dígito (`3`, `6b`,
  `A1`, `2.1`). Un encabezado más profundo que extiende N (`#### Task 3a` bajo
  `### Task 3`) es una subtarea: va en el brief de la madre y no tiene ola propia.
- `## Setup del worktree`, `## Cierre de ola`, `## Mutación`,
  `## Excluir de la review` y `## Recursos compartidos` van en el header, antes de la primera tarea: `task-brief` extiende la
  última tarea hasta el final del fichero.
- `task-dag --lint` exige en el header `## Cierre de ola` (≥1 comando entre
  backticks), `## Recursos compartidos` y `**Spec:**` (`## Mutación` es
  opcional); por tarea `**Tests:**` con ítem o `ninguno`
  (`n/a` se acepta como sinónimo) y `**Verificación:**` con un comando entre
  backticks en la línea del campo o en un bullet suyo (la prosa debajo no cuenta).
  Con `**Modo:** libre` en el header no exige `**Spec:**` ni
  `## Recursos compartidos`, y sí `## Prior art`
  (cada bullet con veredicto, o `ninguno — <motivo>`) y `## Aceptación` (algún
  bullet, o `n/a — <motivo>`).
- Modo libre: la línea `**Modo:** libre` va en el header, como `**Spec:**`
  (línea propia, antes de la primera tarea), y solo en planes de `exo:factory` sin Workflow (carril grande sin
  Workflow): `**Modo:** libre` es el plan de `exo:factory` cuando no se usa
  Workflow.
- Un plan que no cumple esto no rompe nada: `orchestrate` cae a secuencial y
  lo deja visible.
