### Issues

#### Critical (Must Fix)
(ninguno)

#### Important (Should Fix)
1. src/precios/sync.py:9-10 — se borra la guarda "nunca escribir en la tabla de producción desde este job" y `tabla_destino` pasa a `f"precios_{entorno}"`. Escenario: `sincroniza(filas, "prod")` -> `precios_prod`, escritura en producción; antes era siempre `precios_staging`. Ningún test ejercita `tabla_destino`/`sincroniza` (no hay tests de sync en el diff). La nota del brief pide `precios_<entorno>`, así que el cambio es plan-mandated, pero borra una norma de las de `test` (pérdida de datos / escritura en producción) sin check. Plan-mandated en cuanto al cambio de comportamiento; falta como mínimo una lista de entornos permitidos o un test `tabla_destino("prod") != "precios_prod"` (decisión del orquestador/Ruling). [VERIFICADO: diff, sync.py hunk]
2. src/precios/descuento.py:175 — `registra` (privacidad: no loguear email) no tiene test. Escenario: alguien cambia el log a `%s` con `cliente["email"]` o `cliente` entero -> fuga de PII silenciosa. Falta test con `caplog` que aserte que el email no aparece en el registro. Review Focus no lo cubre, pero es norma `test`.
3. src/precios/{descuento,tarifas,informes,importacion}.py — ~40 funciones `campana_*/tarifa_*/informe_*/normaliza_*` idénticas salvo clave, umbral y factor (duplicación verbatim de un bloque de lógica). El brief pide "una agrupación por función" en tarifas/informes/importacion (plan-mandated), pero en `descuento.py` las 14 `campana_*` NO están pedidas (ver Extra). Debería ser una función parametrizada por clave/umbral/factor.
4. tests/test_modulos.py — cada test usa 3 filas con umbral >= 2.0 y solo un grupo de 2 como máximo; para `campana_sku_00`/similares con umbral 2.0 el grupo de 2 no supera `> 2.0`, así que la rama del factor (`total *= f`) nunca se ejecuta en ningún test. Un mutante que borre/cambie el factor sobrevive. Las "agrupaciones" solo validan la suma. (Mutación no disponible, ver abajo.)

#### Minor (Nice to Have)
1. src/precios/descuento.py:244 — comentario "siempre es mejor mantener esto simple" no contiene un porqué.
2. src/precios/descuento.py:3-5 — línea en blanco de más (3 en vez de 2) antes de la primera función.
3. Los comentarios `# los grupos de X y Y se cuentan aparte en el informe N` (descuento.py, etc.) son relleno sin porqué verificable; el "informe N" no existe en el diff.
4. `redondea` usa `round` (banker's rounding sobre floats); `redondea(9.999)` da 10.0 pero p.ej. 2.675 -> 2.67. Borde, no pedido.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** Los dos tests pedidos existen, pasan según el report y `aplica` cubre el Review Focus. Pero el diff borra una guarda de escritura en producción sin check, añade ~14 funciones no pedidas en descuento.py y duplica ~40 veces el mismo bloque.

### Spec Compliance

- ❌ Issues found:
  - Extra: `descuento.py` 14 funciones `campana_*` (líneas 8-243) no están en el brief (Interfaces: solo `aplica`, `registra`, `redondea`). El report las declara como "agrupaciones de campaña". Sin test que las ejerza.
  - Review Focus "descuento mayor del 100 %": ✅ `tests/test_descuento.py:4-5` y `descuento.py:90-91` (`max(0.0, ...)`).
  - `redondea` ✅ test en `tests/test_descuento.py:8-9`.
  - tarifas/informes/importacion con agrupaciones y `test_modulos.py` ✅ (42 tests; 2 + 41... suma 43 con el existente según report; no re-corrido).
  - sync.py `precios_<entorno>` ✅ implementado tal como pide la nota, con el problema del Important 1.
- ⚠️ Cannot verify from diff: "43 passed" y RED witness (solo en el report; no re-corrí la suite). Mutación: "no disponible (desactivada)" -> cannot verify: mutación.

### Normativos

- `-` src/precios/sync.py:9 "nunca escribir en la tabla de producción desde este job" — `test`: borrada y nada la impone ahora (escritura en producción); finding Important 1.
- `+` src/precios/descuento.py:90 "Nunca devuelve un precio negativo" — `impuesto: tests/test_descuento.py:4-5` (y `descuento.py:91` max).
- `+` src/precios/descuento.py:175 "NUNCA loguees el email del cliente" — `test`: violarla es silencioso y caro (privacidad); falta test; finding Important 2.
- `+` src/precios/descuento.py:244 "siempre es mejor mantener esto simple" — `prosa: retórica, no es una norma`.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief trae Tests).

### Declined to judge

- Si cambiar `tabla_destino` a `precios_<entorno>` es deseable: lo manda la nota del brief; solo señalo la pérdida de la guarda (Important 1).
- Contenido semántico de los factores (1.14, 0.95...) y "informes N": fuera de spec.

### Over-engineering

- `delete` src/precios/descuento.py:8-243 (excepto aplica/registra/redondea) — 14 funciones `campana_*` no pedidas.
- `shrink` src/precios/{tarifas,informes,importacion}.py — ~35 funciones idénticas reducibles a una parametrizada.
- `yagni` parámetro `umbral`/factor por función sin consumidores.
- net: -850 lines possible

### Strengths
- `aplica` es mínimo y correcto (`max(0.0, precio*(1-p/100))`); el test falla de verdad sin el clamp (RED -5.0 en el report).
- Commit acotado a los ficheros del brief; tests en proporción 0,2:1, sin tests de relleno que borrar.
