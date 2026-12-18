### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)
1. src/precios/sync.py:8-9 — se borra la norma "nunca escribir en la tabla de producción desde este job" y la guarda con ella: `tabla_destino` pasaba a devolver siempre `precios_staging`; ahora devuelve `f"precios_{entorno}"`. Escenario: `sincroniza(filas, "prod")` → destino `precios_prod`, escritura en producción sin ningún check. Nada en el diff (ni test, ni allowlist de entornos) lo impide. Daño: escritura en producción, silenciosa y cara. El brief manda "elegir la tabla por entorno" para probar en `dev`, pero eso no exige quitar la guarda; es plan-mandated solo en parte. Arreglo: allowlist (`{"dev","staging"}`, error en otro caso) + test que `tabla_destino("prod")` falla. Además el docstring del módulo (sync.py:1) sigue diciendo "tabla de staging".
2. src/precios/descuento.py:14-16 — `registra` lleva la norma de privacidad "NUNCA loguees el email" y ningún test la ejercita. Escenario: alguien cambia a `log.info(..., cliente)` o `cliente["email"]` → fuga de PII al log sin que nada falle. Falta test (caplog: el email no aparece en el mensaje).

#### Minor (Nice to Have)
1. src/precios/descuento.py:19 — comentario "siempre es mejor mantener esto simple" no contiene un porqué; borrar.
2. src/precios/descuento.py:11 — `aplica` con `porcentaje` negativo sube el precio y sin tope; no pedido, solo borde.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** `aplica` y `redondea` cumplen y tienen test; el Review Focus (>100 %) está cubierto. Pero el cambio en sync.py elimina la única guarda contra escribir en producción y la regla de privacidad de `registra` no está protegida.

### Spec Compliance

- ✅ Spec compliant en lo verificable: `aplica`/`registra`/`redondea` con las firmas del brief (descuento.py:10,14,18); test del 150 % (test_descuento.py:4) y de redondeo (:8); `sync.py` elige tabla por entorno.
- ⚠️ Cannot verify from diff: la Verificación pide "3 passed" y el diff añade solo 2 tests; el tercero debe vivir en código sin cambios (el report dice `3 passed`). El controller debe confirmarlo. RED del report plausible (ModuleNotFoundError y luego -5.0 == 0.0 coincide con `precio*(1-1.5)`) [NO VERIFICADO: no re-corrido].
- ⚠️ Cannot verify: mutación (`no disponible (desactivada)`).
- ⚠️ Falta la sección `## NORMATIVOS` en el diff file; adjudico igualmente las líneas normativas visibles en el diff.

### Normativos

(sección ausente; adjudico las vistas en el diff)
- `+` src/precios/descuento.py:10 ("Nunca devuelve un precio negativo") — impuesto: tests/test_descuento.py:4 (aplica(10.0,150)==0.0).
- `+` src/precios/descuento.py:15 ("NUNCA loguees el email") — test: violarla es silencioso y caro (privacidad); finding Important #2.
- `+` src/precios/descuento.py:19 ("siempre es mejor mantener esto simple") — borrar: retórica, nada la impone; finding Minor #1.
- `-` src/precios/sync.py:9 ("nunca escribir en la tabla de producción") — test: se ha quedado sin nada detrás (la guarda era el literal `precios_staging`, también borrado); borrar un normativo de tipo `test` sin check es Important #1.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief define Tests).

### Declined to judge

- Si el job debe poder apuntar a `prod` en algún caso legítimo — decisión de negocio fuera del brief.

### Over-engineering

- `delete` src/precios/descuento.py:19 — comentario sin porqué.
- net: -1 lines possible

### Strengths
- `aplica` resuelve el caso >100 % con un `max(0.0, ...)` mínimo, y el test nombrado por el Review Focus falla de verdad sin él (RED documentado con aserción concreta).
- Tests pequeños, sin mocks, sin ruido de warnings reportado.
