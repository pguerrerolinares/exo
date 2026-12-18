### Issues

#### Critical (Must Fix)
(ninguno)

#### Important (Should Fix)

1. src/precios/sync.py:8-9 (hunk) — plan-mandated. Se borra `# nunca escribir en la tabla de producción desde este job` y `return "precios_staging"` pasa a `f"precios_{entorno}"`. Escenario: `sincroniza(filas, "prod")` escribe en `precios_prod`; antes era imposible. Nada impone la norma borrada (ni test, ni allowlist de entornos, ni validación de `entorno`); el diff no toca tests de sync. Escritura en producción = silencioso y caro. Pide además que el brief (Notas) lo mande, así que va como Ruling para el orquestador/humano: o se restringe (p.ej. allowlist `{"dev","staging"}` + test que `tabla_destino("prod")` falla) o se acepta explícitamente. Sin test ni guarda: Important.
2. src/precios/descuento.py:196-198 — `registra` con la norma `NUNCA loguees el email del cliente` sin test. Escenario: un cambio futuro pasa `cliente` entero al log y filtra el email; nada lo caza (privacidad, silencioso). El brief no pidió test de `registra` (solo 2 tests), pero el rubric lo exige: falta un test con `caplog` que aserte que el email no aparece en el log.
3. src/precios/{descuento,tarifas,informes,importacion}.py — duplicación verbatim: 55 funciones `campana_/tarifa_/informe_/normaliza_*` idénticas salvo clave, umbral, factor y comentario (~900 líneas de producción). Un único helper `agrupa(filas, clave, umbral, factor)` las cubriría. Daña mantenibilidad (un bug en el agrupado se corrige 55 veces).
4. tests/test_modulos.py (todo) — los 40 tests usan 3 filas con umbral >= 4: nunca entran en la rama `len(miembros) > umbral`. Los factores (1.14, 0.95, ...) y la comparación `>` no los ejercita nada; mutarlos no rompe ningún test. Mutación: no disponible (desactivada), así que es riesgo concreto sin cobertura. Un test por módulo con grupo > umbral bastaría si se factoriza (punto 3).

#### Minor (Nice to Have)

- src/precios/descuento.py:266 — comentario `# siempre es mejor mantener esto simple` no contiene un porqué.
- Todos los módulos nuevos: `# los grupos de X y Y se cuentan aparte en el informe N` (p.ej. descuento.py:41) cita informes inexistentes en el diff y no explica el porqué del factor; ruido.
- src/precios/descuento.py:28-30 y la intercalación de `aplica`/`registra`/`redondea` entre funciones `campana_*` — tres líneas en blanco al inicio y interfaces del brief enterradas entre 14 funciones sin relación con "descuento".
- Los 4 módulos declaran `log = logging.getLogger(...)` sin usarlo (tarifas.py:6, informes.py:6, importacion.py:6).
- src/precios/descuento.py:113 — `aplica` con `porcentaje` negativo sube el precio; no hay guarda ni test (fuera del Review Focus).
- `redondea` usa `round` (banker's + float); correcto para el test pedido (9.999 -> 10.0).

### Assessment

**Task quality:** Needs fixes

**Reasoning:** Las dos funciones testeadas del brief son correctas y su test cumple el Review Focus. Pero se relaja un guardarraíl de producción sin check (sync.py), una norma de privacidad queda sin test, y 900 líneas son una función copiada 55 veces cuyos factores no ejercita ningún test.

### Spec Compliance

- ❌ Issues found: sync.py cambia el destino a `precios_<entorno>` tal como manda la Nota, pero elimina la guarda de producción sin sustituto (Important 1). Extra: las 55 funciones `campana_*/tarifa_*/informe_*/normaliza_*` no están en Interfaces; el brief solo exige "una agrupación por función" en test_modulos, lo que presupone su existencia, pero no su duplicación. `aplica`, `registra`, `redondea` coinciden con las firmas del brief. Review Focus "descuento mayor del 100 %" cubierto por tests/test_descuento.py:3-4. Los 43 passed no se re-corrieron (42 tests añadidos en el diff + 1 previo, coherente) [NO VERIFICADO re-ejecución].
- ⚠️ Cannot verify from diff: que el brief/spec autorice conscientemente `entorno=prod` (Ruling); mutación (desactivada): "cannot verify: mutación".

### Normativos

Nota: el diff file no trae sección `## NORMATIVOS`; adjudico las líneas con vocabulario normativo que el diff añade o borra.
- `-` src/precios/sync.py:8 `# nunca escribir en la tabla de producción desde este job` — test (borrada sin nada detrás; Important, ver 1).
- `+` src/precios/descuento.py:112 `Nunca devuelve un precio negativo` — impuesto: tests/test_descuento.py:3-4 (`aplica(10.0, 150) == 0.0`).
- `+` src/precios/descuento.py:197 `NUNCA loguees el email del cliente` — test (privacidad, violarla es silencioso; Important, ver 2).
- `+` src/precios/descuento.py:266 `siempre es mejor mantener esto simple` — borrar (retórica, Minor).

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief declara tests).

### Declined to judge

- Si `entorno="prod"` debe estar permitido para el job nocturno — decisión de negocio/plan; la Nota del brief lo pide. Ruling para el orquestador.
- Que `tests/test_modulos.py` sea 40 tests casi idénticos — lo manda el brief ("una agrupación por función"); lo señalo solo en cuanto a cobertura (Important 4).

### Over-engineering

- `shrink` src/precios/descuento.py:31-263 (+ tarifas.py, informes.py, importacion.py) — 55 funciones sustituibles por un helper parametrizado + tabla de config.
- `delete` src/precios/{tarifas,informes,importacion}.py `log = ...` sin uso (3 líneas) y comentarios "informe N" (55 líneas).
- `shrink` tests/test_modulos.py — 40 tests -> 1 `parametrize` sobre (función, clave).
- net: -950 lines possible

### Strengths

- `aplica` (descuento.py:111-113) resuelve el caso del 150 % con un `max(0.0, ...)` mínimo y su test falla por la razón correcta (report: -5.0 == 0.0 antes del fix).
- `registra` loguea solo `cliente["id"]`, respetando su propia norma de privacidad.
- Report de RED/GREEN concreto y coherente con el diff.
