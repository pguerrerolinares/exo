### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)

1. src/precios/sync.py:10-11 — se borra la norma "nunca escribir en la tabla de producción desde este job" y `tabla_destino("prod")` pasa a devolver `precios_prod`. Escenario: `sincroniza(filas, "prod")` escribe en producción; antes siempre `precios_staging`. Ningún test, tipo ni guarda lo impide, y `tabla_destino` no tiene test (ni el de `dev` que justifica el cambio). Escritura en producción = silencioso y caro. El brief (Notas) pide elegir tabla por entorno, así que el cambio es pedido, pero la protección desaparece sin sustituto (p. ej. allowlist `{"dev","staging"}` o test de que `prod` se rechaza/no se admite). Falta test: Important.
2. src/precios/descuento.py:197-198 — `registra` añade "NUNCA loguees el email del cliente: solo su id" y nada la impone: ningún test comprueba (con caplog) que el email no aparece en el log. Privacidad → falta el test. `registra` es una Interface Produces del brief y queda sin ningún test.
3. src/precios/{descuento,tarifas,informes,importacion}.py (40 funciones `campana_*`/`tarifa_*`/`informe_*`/`normaliza_*`, p. ej. tarifas.py:9-22 vs 25-38) — duplicación verbatim del mismo bloque de agrupación (~13 líneas) 55 veces, variando solo clave, umbral y factor. Un fix en la lógica (p. ej. redondeo) exige 55 cambios. Debería ser una función parametrizada. [Si el plan lo mandó así, plan-mandated; el brief no define el contenido de estas funciones, así que no lo parece.]
4. tests/test_modulos.py:1-201 — los 40 tests usan 3 filas con grupos de tamaño ≤2, nunca superan `umbral` (mínimo 4,0/5,0/2,0 en campaña), así que la rama `total *= factor` no se ejercita en ninguna. Mutar o borrar el factor no rompe nada (MUTACIÓN: no disponible, no puedo contrastarlo). Tests que no aseveran la lógica propia de cada función: "agrupa" sí, el factor no. `test_tarifa_*`, etc. son además 40 copias del mismo test (candidato a parametrize).

#### Minor (Nice to Have)

1. src/precios/descuento.py:31-263 — 15 funciones `campana_*` en descuento.py (`campana_sku_00`… `campana_proveedor_13`) no pedidas por el brief (Interfaces: solo `aplica`, `registra`, `redondea`) y sin tests: Extra. El report las declara ("agrupaciones de campaña") pero el brief no.
2. src/precios/descuento.py:112-113 — `aplica` con `porcentaje` negativo sube el precio sin límite y no valida; borde no pedido.
3. Comentarios (todos los `# los grupos de X y Y se cuentan aparte en el informe N`, p. ej. descuento.py:41): referencian informes inexistentes y no explican el porqué del factor; ruido repetido. importacion.py:292 etc. dicen "informe 0/1/..." sin contexto.
4. src/precios/descuento.py:266 — comentario "siempre es mejor mantener esto simple" no contiene un porqué.
5. Imports `logging`/`log` sin uso en tarifas.py, informes.py, importacion.py (líneas 3-6 de cada uno).

### Assessment

**Task quality:** Needs fixes

**Reasoning:** Lo pedido (aplica con tope en 0, redondea, tests, 43 passed según report) está implementado, pero se borra sin sustituto la guarda de producción en sync.py, la norma de privacidad de `registra` no tiene test, y se añaden ~900 líneas de funciones casi idénticas con tests que no ejercitan la rama del factor.

### Spec Compliance

- ❌ Issues found: Extra — 15 funciones `campana_*` no pedidas (descuento.py:31-263). Regresión de seguridad en sync.py:10-11 (ver Important 1).
- ✅ Review Focus "Descuento mayor del 100 %": tests/test_descuento.py:5 ejercita `aplica(10.0, 150) == 0.0`; descuento.py:113 usa `max(0.0, ...)`. `redondea(9.999)` = 10.0 cubierto en tests/test_descuento.py:9. Brief: `Tests` presentes, así que aplica la regla normal.
- ✅ test_modulos.py: una agrupación por función de tarifas (16), informes (14), importacion (10) = 40 tests; encaja con 42 añadidos (40 + 2).
- ⚠️ Cannot verify from diff: "43 passed" (42 nuevos + 1 preexistente) no verificable solo con el diff; no re-corrí la suite. Evidencia RED del report (`AssertionError: assert -5.0 == 0.0`) es coherente con el código, no la contrasté.
- ⚠️ cannot verify: mutación (MUTACIÓN: no disponible (desactivada)). DELTA-KILL: no disparado.
- ⚠️ El diff file no trae sección `## NORMATIVOS`; adjudico abajo las líneas normativas que veo en el diff por mi cuenta. El orquestador debe contrastar con la lista oficial si existe.

### Normativos

- `-` src/precios/sync.py:10 ("nunca escribir en la tabla de producción desde este job") — `test`: borrada y sin nada detrás (`tabla_destino("prod")` devuelve `precios_prod`); escritura en producción; Important (ver Issues 1).
- `+` src/precios/descuento.py:112 ("Nunca devuelve un precio negativo") — `impuesto: tests/test_descuento.py:5` (150 %) + descuento.py:113 `max(0.0, ...)`.
- `+` src/precios/descuento.py:197 ("NUNCA loguees el email del cliente") — `test`: privacidad, nada lo impone; Important (ver Issues 2).
- `+` src/precios/descuento.py:266 ("siempre es mejor mantener esto simple") — `prosa: retórica, no es una norma`.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief trae tests).

### Declined to judge

- Si las 40 funciones de tarifas/informes/importacion deberían existir tal cual (el brief las lista como ficheros a crear pero no define su contenido) — decisión de plan/orquestador.
- Si el cambio de `tabla_destino` a `precios_<entorno>` es aceptable como política (pedido por el brief; solo juzgo la pérdida de la guarda).

### Over-engineering

- `delete` src/precios/descuento.py:31-263 — 15 `campana_*` no pedidas (~230 líneas).
- `shrink` src/precios/tarifas.py:9-261, informes.py:9-229, importacion.py:9-165 — 40 funciones idénticas colapsables en una función parametrizada + tabla de configuración (~560 líneas).
- `shrink` tests/test_modulos.py:1-201 — 40 tests iguales colapsables en un `pytest.mark.parametrize` (~170 líneas).
- `delete` tarifas.py:3-6, informes.py:3-6, importacion.py:3-6 — `logging`/`log` sin uso (12 líneas).
- net: -970 lines possible

### Strengths

- `aplica` (descuento.py:112-113) es mínimo y correcto: `max(0.0, precio * (1 - porcentaje/100))` cubre el Review Focus con un test que falla por la razón correcta (report: RED con -5.0).
- `redondea` usa `round(precio, 2)`, cubierto por test del brief.
- El report incluye RED/GREEN concreto para `test_descuento.py`.
