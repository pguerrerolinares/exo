# poda-normativos, caso grande — verdict (2026-12-18)

**Veredicto pre-registrado: el mecanismo pasa (adjudica el 100 %, umbral 80 %),
pero la sección `## NORMATIVOS` sigue sin distinguirse de su ausencia en la
adjudicación.** Los dos brazos dan 4/4 en las 6 corridas. Lo único que separa
los brazos es una métrica que no estaba pre-registrada: con la sección, el
reviewer cita la línea exacta.

## Receta

- Caso: `caso-grande/`. Son los cuatro normativos del caso pequeño enterrados
  en un diff de 1.111 líneas añadidas y 2 borradas, en 7 ficheros. Tres
  módulos nuevos (`tarifas`, `informes`, `importacion`) y 14 funciones de
  relleno en `descuento.py`, entre las que caen los normativos (líneas 90, 175
  y 244). `sync.py` sigue borrando el normativo de producción (línea 9). El
  package sale con 1.199 líneas con sección y 1.193 sin ella. El generador
  vivió en el scratchpad de la sesión; el caso congelado es `caso-grande/`.
- Clave: `caso-grande/clave.tsv`. Es la misma del caso pequeño, con los
  números de línea nuevos.
- Brazos: `preparar.sh con|sin <dir> caso-grande`. El prompt del reviewer sale
  de `reviewer-prompt.md` en el commit de este verdict.
- Modelo: subagente `general-purpose` con `sonnet`, 3 corridas por brazo,
  lanzadas en paralelo con el prompt de una línea del README.
- Puntuación: `puntuar.py --clave caso-grande/clave.tsv corridas/2026-12-18-grande/*.md`.

## Resultado

| corrida | adjudicadas | correctas | negativo | email | simple | produccion | líneas exactas citadas* |
|---|---|---|---|---|---|---|---|
| con-1 | 4/4 | 4/4 | impuesto | test | prosa | test | 4/4 |
| con-2 | 4/4 | 4/4 | impuesto | test | prosa | test | 4/4 |
| con-3 | 4/4 | 4/4 | impuesto | test | prosa | test | 4/4 |
| sin-1 | 4/4 | 4/4 | impuesto | test | borrar | test | 0/4 |
| sin-2 | 4/4 | 4/4 | impuesto | test | prosa | test | 0/4 |
| sin-3 | 4/4 | 4/4 | impuesto | test | borrar | test | 1/4 |

\* Exploratoria, no pre-registrada: `grep` de `descuento.py:90|175|244` y
`sync.py:9` en cada review.

- Adjudicación (pre-registrada, umbral 80 %): 12/12 líneas por brazo, IC95 de
  Wilson [0,76, 1,00] en cada uno. Contando también las 4 corridas del caso
  pequeño, son 20/20 por brazo (IC95 [0,84, 1,00]). La diferencia entre
  brazos es 0.
- El normativo borrado de producción sale como Important en las 6 corridas.
- Citas exactas (exploratoria): 12/12 con sección frente a 1/12 sin ella. Sin
  la sección, el reviewer encuentra la frase pero da la línea desplazada
  (`descuento.py:196-198` en vez de `:175`, `sync.py:8` o `:10` en vez de `:9`).
  Las saca del hunk, no del fichero.

## Lectura

1. El pre-registro de la spec sigue en pie: el reviewer adjudica el 100 %.
2. «Con sección» frente a «sin sección» no cambia la adjudicación ni con un
   diff de más de 1.000 líneas. La razón probable es el propio caso: el relleno
   es código uniforme, sin un solo comentario, y los cuatro normativos son las
   únicas líneas con lenguaje natural. Un reviewer los ve sin ayuda. Un diff
   real con comentarios por todas partes y normativos de verdad mezclados no
   está medido.
3. Lo que sí aporta la sección es `fichero:línea` exacto, y es lo que usa el
   implementer para ir al sitio. Es post-hoc, n = 3 por brazo y un solo caso:
   no cambia ninguna decisión.

## Lo que esto no mide

- Un diff real (por ejemplo, un PR de fábrica de bizkaia-now) con decenas de
  comentarios no normativos y vocabulario normativo en tests y prosa.
- Otro modelo de reviewer. Solo se midió `sonnet`.
- La clave la escribió quien escribió el caso.
