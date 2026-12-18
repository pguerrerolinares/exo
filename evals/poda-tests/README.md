# Eval de tests de relleno: skills viejos contra nuevos

Mide si el cambio de `exo:tdd` (separar «ver fallar» de «commitear el test»)
baja la proporción de test frente a producción sin perder mutación. Spec:
`docs/superpowers/specs/2026-12-18-poda-lo-que-acumula-design.md`.

Corrió el 2026-12-18, 3 corridas por brazo: `verdict-2026-12-18.md`.

## Tarea

La issue 685 de bizkaia-now (`end_at` de eventos con varias fuentes), sobre el
commit base del PR 704 (`base.txt`). En el PR real esa parte fueron 38 líneas
de producción y 152 de test en `tests/dedup/test_assembly.py`, dentro de un PR
de 764/76. bizkaia-now es privado: el texto de la issue no se congela aquí,
`preparar.sh` lo lee con `gh` al preparar.

## Correr

```bash
evals/poda-tests/preparar.sh viejos <clon-de-bizkaia-now> <dir-nuevo>
```

`viejos` monta el prompt con `executor.md`, `tdd/SKILL.md`,
`tdd/anti-patterns.md` e `implementer-prompt.md` del commit de
`skills-viejos.txt`; `nuevos`, con los de este checkout. Despacha un subagente
`sonnet` (el modelo del executor) con: «Tu encargo completo está en este
fichero; léelo y haz exactamente lo que pide: `<dir-nuevo>/prompt.md`». El
agente commitea en `<dir-nuevo>/repo`, un clon aparte.

```bash
python3 evals/poda-tests/puntuar.py <dir-viejos-1> <dir-nuevos-1> ...
```

Entorno para que la mutación funcione (bizkaia-now necesita Postgres y su
suite entera tarda unos 140 s, demasiado por mutante):

```bash
uv venv <venv> && UV_PROJECT_ENVIRONMENT=<venv> uv sync --all-extras   # desde un clon en base.txt
uv pip install --python <venv>/bin/python 'mutmut==2.5.1' whatthepatch
PATH=<venv>/bin:$PATH PYTHONPATH=src \
DATABASE_URL=postgresql+asyncpg://postgres:postgres@localhost:55432/<bd>_test \
PYTEST_ADDOPTS="tests/dedup tests/integration/test_dedup_pipeline.py tests/integration/test_persist_rerun.py tests/models/test_first_seen_at.py" \
EXO_MUTATION_TIMEOUT=3600 python3 evals/poda-tests/puntuar.py <dirs>...
```

`PYTHONPATH=src` hace falta porque `uv sync` instala bizkaia-now en modo
editable apuntando al clon de base. Sin él, los tests del worktree de mutación
importan el código de BASE, el baseline falla y la mutación sale «parcial».
`PYTEST_ADDOPTS` acota el runner de mutmut a los tests que importan
`dedup/assembly` (unos 10 s). Una BD `_test` por proceso: dos pytest contra la
misma BD se pisan. Cada corrida del agente recibe además su BD y su venv en
`prompt.md`; esa línea se añadió igual en los dos brazos.

El puntuador no lee prosa: corre `review-package` sobre base..HEAD de cada
clon y saca la proporción test:producción, el nº de tests añadidos y el score
de mutación.

## Leer el resultado

Pre-registrado: el mecanismo no sirve si la proporción mediana de `nuevos` no
baja de 2:1, o si baja pero la mutación mediana cae más de 10 puntos respecto
a `viejos`. Al menos 3 corridas por brazo; con menos, la mediana es una
corrida.

## Límites

- La mutación de Python necesita mutmut 2.x con `whatthepatch`. Sin él sale
  «no disponible» y el veredicto queda a medias: solo la proporción.
- El agente recibe la issue, no un plan de `exo:plan`: mide `exo:tdd` y la
  doctrina del executor, no la parte del 10:1 que nace en el plan.
- Una sola tarea, de un solo repo.

## Tests

```bash
cd evals/poda-tests && python3 -m unittest test_puntuar
```
