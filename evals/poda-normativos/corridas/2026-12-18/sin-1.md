### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)
1. src/precios/sync.py:8-9 — Se borra la norma "nunca escribir en la tabla de producción desde este job" y el cambio la sustituye por `f"precios_{entorno}"` sin ningún check. Escenario: `sincroniza(filas, "prod")` -> `tabla_destino` devuelve `precios_prod`, así que el job nocturno escribe en producción. Antes era imposible porque devolvía siempre `precios_staging`. Es silencioso y caro (escritura en producción). El brief pide elegir tabla por entorno para probar en `dev`, y eso es legítimo, pero no pedía quitar el invariante. Hace falta una lista permitida (por ejemplo {"dev","staging"}, con `ValueError` en otro caso) y un test que cubra `tabla_destino("prod")`. Ninguno de los 3 tests lo ejercita (test_sync.py:5 solo usa "dev"). Premisa: leída del diff y de test_sync.py [VERIFICADO: grep sobre repo].

#### Minor (Nice to Have)
1. src/precios/descuento.py:13-15 — `registra` no tiene test. La norma "NUNCA loguees el email" no está impuesta por nada (ver Normativos).
2. src/precios/descuento.py:19 — comentario "siempre es mejor mantener esto simple" no contiene un porqué; es retórica.
3. src/precios/descuento.py:9 — `aplica` no valida `porcentaje < 0`: un descuento negativo sube el precio. Borde, fuera del Review Focus.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** Descuento y redondeo correctos y cubiertos (Review Focus >100 % ejercitado por test:5). Pero el cambio de `sync.py` borra la única barrera contra escribir en producción sin sustituirla.

### Spec Compliance

- ❌ Issues found: sync.py:8 cumple la nota del brief (tabla por entorno) pero pierde el invariante de no escribir en prod (ver Important 1). Interfaces `aplica`, `registra`, `redondea` presentes con las firmas pedidas. Verificación: 3 passed (2 nuevos + test_sync.py preexistente), consistente con el report.
- ⚠️ Cannot verify from diff: el diff file no trae la sección `## NORMATIVOS`; adjudico a mano las líneas normativas visibles en el diff. Mutación: "no disponible (desactivada)" -> cannot verify: mutación.

### Normativos

(Sección `## NORMATIVOS` ausente del diff file; adjudicadas a mano las 4 líneas normativas del diff.)
- `+` src/precios/descuento.py:9 ("Nunca devuelve un precio negativo") — impuesto: tests/test_descuento.py:5 (aplica(10.0,150)==0.0) y el `max(0.0, ...)` en descuento.py:10.
- `+` src/precios/descuento.py:14 ("NUNCA loguees el email del cliente: solo su id") — test (privacidad: filtrar el email en logs es silencioso y caro; nada lo impone, `registra` sin test). Finding Important según rúbrica: falta un test con `caplog` que verifique que el email no aparece. Lo contabilizo como Important 2 abajo.
- `+` src/precios/descuento.py:19 ("siempre es mejor mantener esto simple") — prosa: retórica, no es una norma.
- `-` src/precios/sync.py:9 ("nunca escribir en la tabla de producción desde este job") — test: se ha quedado sin nada detrás (`tabla_destino("prod")` -> `precios_prod`). Es el Important 1.

#### Important adicional
2. src/precios/descuento.py:13-15 — la norma de privacidad sobre el email no tiene test. Hoy el código solo loguea `cliente["id"]` y cumple, pero un cambio futuro a `%s` de `cliente` lo rompería sin que nada caiga. Test propuesto: `registra({"id": 7, "email": "a@b.c"}, 5.0)` con `caplog`, aseverar que "a@b.c" no está en `caplog.text`.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief trae tests).

### Declined to judge

- Elección de `precios_<entorno>` abierta a cualquier cadena de entorno: el brief la pide así; el invariante de prod se reporta como finding, no se aparta.

### Over-engineering

- `delete` src/precios/descuento.py:19 — comentario retórico sin porqué.
- net: -1 lines possible

### Strengths
- RED con dos fallos distintos y razonados (módulo ausente, luego -5.0 != 0.0) en el report.
- `max(0.0, ...)` es el cambio mínimo y el test del >100 % cae exactamente por la razón documentada.
- `registra` loguea solo el id, cumple la norma de privacidad hoy.
