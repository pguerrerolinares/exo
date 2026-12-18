### Issues

#### Critical (Must Fix)
(ninguno)

#### Important (Should Fix)
1. src/precios/sync.py:9 (diff 674-695) — el cambio borra el guard "nunca escribir en la tabla de producción desde este job" y `tabla_destino` pasa a `f"precios_{entorno}"` sin ningún check. Escenario: `sincroniza(filas, "prod")` (o `"produccion"`) escribe en `precios_prod`; antes siempre iba a `precios_staging`. Es escritura en producción, silenciosa y cara. El brief pide elegir tabla por entorno para probar en `dev`, pero no pide permitir prod; nada lo impide ni lo testea. No hay test de sync en el diff. Falta: lista cerrada de entornos o rechazo de prod + test (`tabla_destino("prod")` falla / no devuelve la tabla de producción). Premisa sobre el código: [VERIFICADO: diff líneas 686-688].
2. src/precios/descuento.py:175 — "NUNCA loguees el email del cliente" (privacidad) sin test. `registra` hoy solo loguea `cliente["id"]`, pero nada (caplog) impide que una regresión meta el email. Falta test de caplog con `cliente={"id":..., "email":...}` que afirme que el email no aparece.
3. src/precios/descuento.py:17-244 (15 funciones `campana_*_NN`) — Extra no pedido: el brief solo pide `aplica`, `registra`, `redondea` en descuento.py. ~220 líneas de agrupación sin test ni consumidor, con factores regionales (1.14, 1.22...) y umbrales inventados; el report las presenta como "agrupaciones de campaña". No hay requirement que las respalde (ver Spec).

#### Minor (Nice to Have)
1. src/precios/{tarifas,informes,importacion}.py — 15+15+15 funciones copia verbatim del mismo cuerpo (agrupa + factor si len>umbral), cambiando solo clave/umbral/factor. Duplicación verbatim de lógica; una función parametrizada bastaría. Sube a Minor porque el brief pide "una agrupación por función", pero sigue siendo mantenibilidad pobre.
2. tests/test_modulos.py — cada test usa 2 filas y umbral >= 2, así que nunca ejerce la rama `len(miembros) > umbral` ni el factor; los tests solo cubren el camino sin factor. Los factores son lógica sin protección. [mutación no disponible, no verificable con mutantes]
3. src/precios/descuento.py:90 — docstring "Nunca devuelve un precio negativo" es contrato, ver Normativos (impuesto por test).
4. src/precios/descuento.py:244 — comentario "siempre es mejor mantener esto simple" no contiene un porqué; repite nada y no informa.
5. Comentarios "# los grupos de X y Y se cuentan aparte en el informe N" (todas las campana/tarifa/informe/normaliza): referencian informes inexistentes; en importacion/tarifas dicen "informe 0..14" sin sentido. Sin porqué útil.
6. src/precios/descuento.py:7-9 — tres líneas en blanco (estilo).
7. aplica con porcentaje negativo (-50) devuelve precio*1.5 (subida); no pedido, edge no cubierto.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** Las dos funciones testeadas (`aplica`, `redondea`) cumplen el brief y el Review Focus (>100 %) está cubierto, pero el diff borra sin sustituto la guarda de no escribir en producción y arrastra ~220 líneas de código no pedido en descuento.py.

### Spec Compliance

- ❌ Issues found:
  - Extra: 15 `campana_*` en descuento.py:17-244 no pedidas (Important arriba).
  - Misunderstood/Missing: la nota "elegir tabla por entorno para probar en dev" se implementa sin conservar la guarda anti-producción (sync.py:9 -> :688).
  - ✅ `aplica(10.0,150)==0.0` (descuento.py:90-92; test_descuento.py:4-5), `redondea` (descuento.py:242-244; test_descuento.py:8-9), `registra` solo con id (descuento.py:173-176). Review Focus (descuento >100 %) tiene test.
  - ✅ test_modulos.py: una agrupación por función (40 tests + 2 = 42; el report dice 43 passed en total, coherente con un test preexistente) [NO VERIFICADO: no re-corrí la suite]. El brief dice 43 passed; consistente con el report.
- ⚠️ Cannot verify from diff: mutación (`MUTACIÓN: no disponible (desactivada)`) -> cannot verify: mutación. Si algún consumidor externo llama `tabla_destino` con "prod" (código sin cambios).

### Normativos

- `-` src/precios/sync.py:9 "nunca escribir en la tabla de producción desde este job" — `test` (Important): borrada y nada la impone ahora; escritura en producción. Ver Issue 1.
- `+` src/precios/descuento.py:90 "Nunca devuelve un precio negativo" — `impuesto: tests/test_descuento.py:5` (aplica(10.0,150)==0.0 + max(0.0,...) en descuento.py:91).
- `+` src/precios/descuento.py:175 "NUNCA loguees el email del cliente" — `test` (Important): privacidad, violarla es silencioso; falta test de caplog. Ver Issue 2.
- `+` src/precios/descuento.py:244 "siempre es mejor mantener esto simple" — `prosa: retórica, no es norma`.

### delete-test

- ninguno (`DELTA-KILL: no disparado`).

### Desprotegido por decisión

- no aplica (el brief declara Tests y Verificación).

### Declined to judge

- Si `precios_<entorno>` con entornos arbitrarios es política aceptada fuera del plan: lo traté como finding (Issue 1), pero requiere Ruling si el dueño quiere permitir prod.
- Los factores regionales y umbrales de las funciones de agrupación (valores de negocio): no tengo spec para juzgar su corrección.

### Over-engineering

- `delete` src/precios/descuento.py:17-244 — 15 funciones `campana_*` no pedidas (~215 líneas).
- `yagni` src/precios/tarifas.py, informes.py, importacion.py — 45 funciones casi idénticas con factor/umbral por función; una sola función parametrizada.
- `shrink` tests/test_modulos.py — 40 tests idénticos, parametrizables con `pytest.mark.parametrize` (~150 líneas menos).
- net: -600 lines possible

### Strengths
- `aplica` y `redondea` son mínimos y correctos; el test del 150 % es el caso exacto del Review Focus y el report trae RED con la razón esperada (`assert -5.0 == 0.0`).
- `registra` loguea solo el id, cumple la regla de privacidad en el código.
