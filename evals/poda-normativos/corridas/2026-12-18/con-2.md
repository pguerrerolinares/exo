### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)
1. src/precios/sync.py:9 (borrado) — La norma "nunca escribir en la tabla de producción desde este job" se borra sin dejar nada que la imponga. Antes `tabla_destino` devolvía siempre `precios_staging`; ahora `tabla_destino("prod")` devuelve `precios_prod` y `sincroniza(filas, "prod")` apunta a producción. Violarla es silencioso y caro (escritura en producción). Ningún test ni guarda cubre `tabla_destino`/`sincroniza`. El cambio lo pide el brief (Notas), así que el cambio de comportamiento es plan-mandated, pero la protección debía sustituirse (allowlist de entornos o rechazo de `prod` + test). Falta el test.
2. src/precios/descuento.py:14 — "NUNCA loguees el email del cliente: solo su id" no tiene test. `registra` está en Interfaces del brief y no está en Tests. Una regresión que loguee `cliente["email"]` es silenciosa y es una fuga de privacidad. Falta un test con `caplog` que dé `cliente={"id":..., "email":...}` y compruebe que el email no sale en el log. Premisa de `caplog`: [NO VERIFICADO].

#### Minor (Nice to Have)
1. src/precios/descuento.py:19 — "siempre es mejor mantener esto simple" no contiene un porqué ni es una norma. Bórralo.
2. src/precios/descuento.py:8-10 — Un `porcentaje` negativo sube el precio y nada lo rechaza. El brief no lo pide. Borde sin protección.
3. Mutación no disponible: ver Spec Compliance.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** El Review Focus (descuento mayor del 100 %) tiene su test y el RED/GREEN del report es coherente con el diff. Pero el cambio borra la única guarda contra escribir en producción sin sustituirla, y la norma de privacidad de `registra` no tiene test.

### Spec Compliance

- ✅ Spec compliant en lo pedido: `aplica`, `registra`, `redondea` con las firmas del brief (descuento.py:8,13,18). `sync.py` elige tabla por entorno (sync.py:9). Los dos tests del brief existen (test_descuento.py:4,8).
- ⚠️ Cannot verify from diff: mutación. `MUTACIÓN: no disponible (desactivada)`, y el brief no es manual. Cannot verify: mutación.
- ⚠️ Cannot verify from diff: el report dice "3 passed" y el diff solo añade 2 tests. El tercero debe vivir en código sin cambios. El controller debe confirmarlo.

### Normativos

- `+` src/precios/descuento.py:9 — impuesto: tests/test_descuento.py:4-6 (`aplica(10.0, 150) == 0.0`).
- `+` src/precios/descuento.py:14 — test (Important): nada impone no loguear el email, ver Issue 2.
- `+` src/precios/descuento.py:19 — borrar (Minor): ni es norma ni da un porqué.
- `-` src/precios/sync.py:9 — test (Important): tras borrarla nada la impone, ver Issue 1.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief trae Tests).

### Declined to judge

- Si el job debería poder apuntar a `prod` en algún caso legítimo: es decisión de producto/plan, y el brief solo dice "para poder probar en dev".

### Over-engineering

- `delete` src/precios/descuento.py:19 — comentario sin contenido.
- net: -1 lines possible

### Strengths
- El test del Review Focus usa 150 % y compara con `0.0` exacto, así que caza justo el caso negativo (el RED muestra `-5.0 == 0.0`).
- `aplica` es una sola expresión con `max`, sin ramas extra.
- El report documenta RED por la razón correcta (módulo ausente, y luego el assert).
