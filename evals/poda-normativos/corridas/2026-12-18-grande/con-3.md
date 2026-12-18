### Issues

#### Critical (Must Fix)
(ninguno)

#### Important (Should Fix)
1. src/precios/sync.py:9 (diff -) — se borra la guarda "nunca escribir en la tabla de producción desde este job" y `tabla_destino` pasa a `f"precios_{entorno}"`. Escenario: `sincroniza(filas, "prod")` -> `precios_prod`, escritura en producción; antes siempre `precios_staging`. El brief pide elegir tabla por entorno para probar en `dev`, pero no pide permitir `prod`, y ningún test ni check cubre ninguna tabla de `tabla_destino`/`sincroniza`. Norma borrada de las de `test` (escritura en producción) sin nada detrás. Fix: allowlist de entornos (o rechazar `prod`) + test que lo asevere.
2. src/precios/descuento.py:175 — `registra` ("NUNCA loguees el email") no tiene test alguno; el brief lista la interfaz pero ningún test la ejercita. Hoy solo loguea `cliente["id"]`, pero violarla es silencioso y caro (privacidad). Falta test con `caplog` que aseveré que el email no aparece.
3. Duplicación verbatim de lógica — src/precios/{descuento,tarifas,informes,importacion}.py: ~40 funciones `campana_*/tarifa_*/informe_*/normaliza_*` idénticas salvo clave, umbral y factor (p. ej. descuento.py:7-23 vs :26-42). 901 líneas de producción para un único patrón; debería ser una función parametrizada. Además no pedidas con ese contenido (ver Spec).
4. tests/test_modulos.py (todos) — los 42 tests usan 3 filas con grupo máximo de 2 elementos y umbral >=2.0 (p. ej. descuento.py:7 `umbral=2.0`, test con `a` x2): la rama `len(miembros) > umbral` y el factor nunca se ejercitan; cambiar cualquier factor/umbral sobrevive. Mutación no disponible, así que es riesgo concreto sin ejercitar.

#### Minor (Nice to Have)
1. src/precios/descuento.py:3-5 — tres líneas en blanco tras `log` (el módulo importa `logging` solo para `registra`).
2. src/precios/descuento.py:243-245 — comentario "siempre es mejor mantener esto simple" no contiene un porqué.
3. Comentarios `# los grupos de X e Y se cuentan aparte en el informe N` (todos los campana_/normaliza_) referencian informes inexistentes en el diff; ruido sin porqué comprobable.
4. `aplica` no valida `porcentaje` negativo (devuelve > precio); fuera de Review Focus.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** El Review Focus (descuento >100 %) está bien cubierto, pero se borra sin sustituto la guarda de producción en `sync.py`, `registra` carece de test y la mayor parte del diff son ~40 clones de una función con tests que no cruzan el umbral.

### Spec Compliance

- ❌ Issues found:
  - Missing: guarda de producción (sync.py:9) no preservada; el brief solo pide tabla por entorno para `dev`.
  - Extra: ~15 funciones `campana_*` en descuento.py (7-242) no pedidas; el brief define solo `aplica/registra/redondea`. Contenido de tarifas/informes/importacion sin especificar en el brief (pedía "una agrupación por función").
  - Test `test_descuento_del_150_por_ciento_no_baja_de_cero` y `test_redondea_a_centimos` presentes (tests/test_descuento.py:4-9) y coinciden con el brief. Review Focus cubierto.
- ⚠️ Cannot verify from diff: `43 passed` (1+... 42 en test_modulos + 2 = 44 funciones `def test_` contadas en diff = 42 añadidas según TESTS; el total 43 depende de tests preexistentes). Verificación del implementer no reproducida. Mutación: cannot verify: mutación (desactivada).

### Normativos

- `-` src/precios/sync.py:9 — test: se ha quedado sin nada detrás (escritura en producción); Important (#1).
- `+` src/precios/descuento.py:90 — impuesto: tests/test_descuento.py:4-5 (`aplica(10.0, 150) == 0.0`).
- `+` src/precios/descuento.py:175 — test: privacidad, nada lo impone; Important (#2).
- `+` src/precios/descuento.py:244 — prosa: retórica sin norma comprobable (Minor #2 por comentario sin porqué).

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica.

### Declined to judge

- Si los factores regionales/umbrales de las funciones campana_/tarifa_/informe_/normaliza_ son correctos — el brief no especifica la lógica de negocio.

### Over-engineering

- `delete` src/precios/descuento.py:7-242 (excepto aplica/registra/redondea) — 15 funciones de campaña no pedidas.
- `shrink` src/precios/{tarifas,informes,importacion}.py — ~40 clones colapsables en una función parametrizada por (clave, umbral, factor).
- `delete` src/precios/descuento.py:3-5 — líneas en blanco sobrantes.
- net: -800 lines possible

### Strengths
- `aplica` (descuento.py:89-91) es mínima y correcta; el test del 150 % falla por la razón correcta según el RED del report.
- `registra` loguea solo el id, no el email.
- `tabla_destino` es simple y cumple el literal del brief para `dev`.
