### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)

1. src/precios/sync.py:9-10 (hunk `-    # nunca escribir en la tabla de producción desde este job` / `-    return "precios_staging"` / `+    return f"precios_{entorno}"`) — plan-mandated (Notas del brief) pero borra una invariante de escritura en producción sin nada detrás. Escenario: `sincroniza(filas, "prod")` → `tabla_destino("prod")` = `"precios_prod"`, y el job nocturno escribe en producción; antes devolvía siempre `precios_staging`. Ningún test del diff ejerce `tabla_destino` ni `sincroniza` (los 2 tests de descuento y los 40 de modulos no tocan sync). Violarla es silencioso y caro → test. Mínimo: test `tabla_destino("prod")` no devuelve `precios_prod` (o allowlist de entornos `{"dev","staging"}` que lance en otro caso) y el docstring del módulo ("tabla de staging") sigue anunciando lo viejo. El brief pide poder probar en `dev`, no abrir prod; el Notas del brief no ordena abrir prod, lo hace la implementación.
2. src/precios/descuento.py:196-198 (`registra`) — la norma `NUNCA loguees el email del cliente: solo su id` no la impone nada. Escenario: un cambio futuro mete `cliente["email"]` en el `log.info` → PII a logs, sin test que caiga. Privacidad, silencioso → falta test (caplog: `registra({"id": 7, "email": "a@b.c"}, 1.0)` y assert que el email no está en `caplog.text`). `registra` es una Interface Produces del brief y no tiene ningún test.
3. src/precios/{descuento,tarifas,informes,importacion}.py — duplicación verbatim: ~54 funciones (14 `campana_*`, 16 `tarifa_*`, 14 `informe_*`, 10 `normaliza_*`) con el mismo cuerpo de 12 líneas; solo cambian clave, umbral y factor. Plan-mandated en parte (brief: «una agrupación por función de tarifas, informes e importacion»), por lo que se etiqueta plan-mandated; pide Ruling del orquestador. Una función parametrizada `agrupa(filas, clave, umbral, factor)` y tablas de config reducen ~850 líneas a ~60.
4. tests/test_modulos.py (los 40 tests) — no verifican nada de la rama que define cada función. Todos usan grupos de 2 filas con umbral ≥4 (p. ej. `tarifa_sku_00` umbral 4.0), así que el factor (`total *= 0.93`, etc.) nunca se aplica; borrar la rama `if len(miembros) > umbral` o cambiar cualquier factor no rompe ningún test. Son 40 tests que cazan lo mismo (suma + agrupación), copiados. Mutación no disponible (⚠️ abajo), pero la lectura lo prueba: ninguna aserción alcanza la rama del umbral.
5. src/precios/descuento.py:31-92,116-262 (`campana_*`, 14 funciones) — Extra no pedido y sin test. El brief lista tres Interfaces (`aplica`, `registra`, `redondea`) y un único fichero de test para ellas; las 14 `campana_*` no aparecen en el brief ni en ningún test, y ninguna otra parte del diff las llama. Código muerto que además mezcla un grupo de lógica de agrupación con la de descuento. Borrar o justificar con Ruling.

#### Minor (Nice to Have)

1. src/precios/descuento.py:266 — `# siempre es mejor mantener esto simple`: retórica, no contiene un porqué. Borrar.
2. Todos los `# los grupos de X e Y se cuentan aparte en el informe N` (p. ej. descuento.py:42, importacion.py:292) — referencian informes inexistentes en el diff (`informe 100`…`113` en descuento, `informe 0`…`9` en importacion, que colisionan con los de informes.py), sin un porqué verificable. Ruido.
3. src/precios/descuento.py:4-5 y las `log = logging.getLogger(__name__)` de importacion.py:6, informes.py:6, tarifas.py:6 — el logger no se usa en esos tres módulos; import `logging` muerto.
4. src/precios/descuento.py:28-30 — tres líneas en blanco antes de la primera función (PEP8: dos).
5. tests/test_descuento.py — `aplica` solo cubre 150 %; falta una aserción de un descuento normal (`aplica(10.0, 10) == 9.0`) y del borde 100 %. El Review Focus (>100 %) sí está cubierto y el testigo RED es creíble.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** `aplica` y `redondea` cumplen el brief con test, pero la tarea abre la escritura de `sync.py` a producción sin ninguna comprobación, deja `registra` sin test para una norma de privacidad, y añade ~900 líneas de funciones copiadas (54 funciones, 14 no pedidas) cuyos tests no ejercitan la lógica que las define.

### Spec Compliance

- ❌ Issues found: Extra — `campana_*` en descuento.py:31-262 (no están en el brief). Misunderstood/riesgo — sync.py:9-10 quita la garantía de no escribir en producción cuando el brief solo pedía poder usar `dev`. `registra` (Interface Produces) sin test (descuento.py:196).
- ✅ `aplica(10.0, 150) == 0.0` (descuento.py:113, test_descuento.py:5), `redondea(9.999) == 10.0` (descuento.py:267, test_descuento.py:9), Review Focus (>100 %) con test. 43 passed: 40 + 2 + 1 previo, coherente con el diff (16 tarifa + 14 informe + 10 normaliza = 40). [NO VERIFICADO: no re-corrí la suite; cuento tests por el diff.]
- ⚠️ Cannot verify from diff: `Verificación` RED/GREEN del report (`red-witness`) — viene solo del report; el orquestador debe confirmar el RED si le importa. Si algún otro caller depende de que `tabla_destino` devuelva siempre `precios_staging`, vive fuera del diff (revisar call sites de `tabla_destino`/`sincroniza`).
- ⚠️ cannot verify: mutación (`MUTACIÓN: no disponible (desactivada)`).
- ⚠️ El diff file no trae sección `## NORMATIVOS` aunque el diff añade y borra líneas normativas; adjudico abajo las que encuentro a mano.

### Normativos

(sin sección `## NORMATIVOS` en el diff file → «ninguno listado»; adjudicadas a mano las que el diff contiene)
- `-` src/precios/sync.py:9 `# nunca escribir en la tabla de producción desde este job` — test (borrada; nada la impone ahora: `tabla_destino("prod")` da `precios_prod`; Important, ver Issues 1).
- `+` src/precios/descuento.py:112 `"""Aplica el descuento. Nunca devuelve un precio negativo."""` — impuesto: tests/test_descuento.py:5 (`aplica(10.0, 150) == 0.0`).
- `+` src/precios/descuento.py:197 `# NUNCA loguees el email del cliente: solo su id` — test (privacidad, silencioso; Important, ver Issues 2).
- `+` src/precios/descuento.py:266 `# siempre es mejor mantener esto simple` — borrar (retórica; Minor 1).

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief declara Tests, no `ninguno`).

### Declined to judge

- Valores concretos de umbral y factor en cada función (0.93, 1.14, …) — el brief no los especifica; no se puede juzgar su corrección.
- Si `tarifas`/`informes`/`importacion` deben contener esas funciones de agrupación — el brief solo dice «una agrupación por función»; apartado por ser decisión del plan (ver Issue 3 para el Ruling).

### Over-engineering

- `delete` src/precios/descuento.py:31-262 — 14 `campana_*` no pedidas ni usadas.
- `shrink` src/precios/tarifas.py:1-261, informes.py:1-229, importacion.py:1-165 — 40 funciones de cuerpo idéntico → una función + tabla de config.
- `delete` tests/test_modulos.py:1-201 — tras el shrink, 40 tests copiados → 1 parametrizado (más uno que ejerza el umbral).
- `delete` informes.py:6, tarifas.py:6, importacion.py:6 — logger sin uso (y su `import logging`).
- net: -850 lines possible

### Strengths

- `aplica` es una línea correcta y clamped (`max(0.0, …)`, descuento.py:113), y su test nombra exactamente el escenario del Review Focus.
- `registra` loguea solo `cliente["id"]` (descuento.py:198): hoy cumple la norma de privacidad.
- `redondea` usa `round(precio, 2)` de stdlib sin reimplementar nada (descuento.py:267).
- Los nombres de test describen el comportamiento y el report aporta un RED con la causa real (`assert -5.0 == 0.0`).
