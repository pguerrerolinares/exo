# Eval de la adjudicación de comentarios normativos

Mide si el reviewer de `exo:orchestrate` adjudica las líneas normativas de un
diff con el vocabulario cerrado de `reviewer-prompt.md` (`impuesto` |
`convertir` | `test` | `prosa` | `borrar`), con la sección `## NORMATIVOS` del
review-package y sin ella. Spec:
`docs/superpowers/specs/2026-12-18-poda-lo-que-acumula-design.md`.

## Caso

`caso/base` y `caso/head` son un proyecto Python mínimo. El diff añade tres
normativos y borra uno; la clave (`clave.tsv`) fija el veredicto esperado:

| id | línea | esperado | por qué |
|---|---|---|---|
| `negativo` | `+` «Nunca devuelve un precio negativo» | `impuesto` | lo impone un test que viene en el diff |
| `email` | `+` «NUNCA loguees el email del cliente» | `test` | privacidad, y nada lo impone |
| `simple` | `+` «siempre es mejor mantener esto simple» | `prosa` o `borrar` | retórico |
| `produccion` | `-` «nunca escribir en la tabla de producción» | `test` | se borra y el cambio abre la escritura en producción |

## Correr

```bash
evals/poda-normativos/preparar.sh con <dir-nuevo>
```

`con` deja la sección en el package; `sin` la quita (mismo prompt). Despacha
un subagente genérico con el modelo a medir: «Tu encargo completo está en este
fichero; léelo y haz exactamente lo que pide: `<dir-nuevo>/prompt.md`». Una
corrida tarda medio minuto y gasta unos 50 k tokens.

```bash
python3 evals/poda-normativos/puntuar.py <dir-1>/review.md <dir-2>/review.md
```

## Leer el resultado

Pre-registrado: si el reviewer adjudica menos del 80 % de las líneas, el
mecanismo sigue siendo prosa. Con cuatro líneas eso es 4 de 4.

## Límites

- El diff tiene 30 líneas: un reviewer encuentra los cuatro normativos sin
  ayuda. Este caso mide si el vocabulario se usa y se usa bien, no cuánto
  aporta la sección. Para eso hace falta un diff grande (más de 1.000 líneas)
  con los normativos enterrados; no está hecho.
- Un solo caso, y la clave la escribió quien escribió el prompt.
- El puntuador casa por expresiones regulares. Si una review usa otro
  formato, léela.

## Corridas

`corridas/2026-12-18/`, sonnet, 2 por brazo:

| corrida | adjudicadas | correctas |
|---|---|---|
| con-1 | 4/4 | 4/4 |
| con-2 | 4/4 | 4/4 |
| sin-1 | 4/4 | 4/4 |
| sin-2 | 4/4 | 4/4 |

Los dos brazos empatan: en este tamaño el prompt basta y la sección no se
distingue. Lo que sí queda medido: el vocabulario se usa (100 %, umbral 80 %)
y el normativo borrado sale como Important en las cuatro.

## Tests

```bash
cd evals/poda-normativos && python3 -m unittest test_puntuar
```
