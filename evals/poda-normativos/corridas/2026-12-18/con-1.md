### Issues

#### Critical (Must Fix)
Ninguno.

#### Important (Should Fix)
1. src/precios/sync.py:9 (borrada) — se borra el comentario «nunca escribir en la tabla de producción desde este job» y `tabla_destino` pasa de `"precios_staging"` fijo a `f"precios_{entorno}"` (sync.py:9 nuevo). Escenario: `sincroniza(filas, "prod")` → destino `precios_prod`, el job nocturno escribe en producción. Antes la norma se cumplía por construcción (literal fijo); ahora no hay allowlist, assert ni test. Escritura en producción = silencioso y caro. Borrar un normativo de tipo `test` sin check es Important. El brief pide elegir tabla por entorno para probar en `dev`, pero no pide permitir `prod`; hace falta test que fije `tabla_destino("prod")` (rechazo o redirección) o una allowlist de entornos (`{"dev","staging"}`) y su test.
2. src/precios/descuento.py:14 — «NUNCA loguees el email del cliente: solo su id» no la impone nada. `registra` (interfaz producida) no tiene test: ninguno de los 2 tests la llama. Escenario: un refactor loguea `cliente` entero o `cliente["email"]` → email en logs, sin fallo. Privacidad = silencioso y caro. Falta test con `caplog`: `registra({"id": 7, "email": "a@b.c"}, 5.0)` y asertar que `"a@b.c"` no está en `caplog.text` y `"7"` sí.

#### Minor (Nice to Have)
1. src/precios/descuento.py:19 — comentario «siempre es mejor mantener esto simple» no contiene un porqué ni describe el código; es retórica. Borrarlo.
2. src/precios/descuento.py:12-15 — `registra` y `redondea` no tienen test; `redondea` sí lo tiene (tests/test_descuento.py:8-9), `registra` no (cubierto en Important 2).
3. tests/test_descuento.py:5-6 — el test usa solo 150; no ejercita el borde exacto 100 % (`aplica(10.0, 100) == 0.0`) ni que el mutante `max(0.0, …)`→ sin clamp en 100 se detecte. Borde, no lógica nueva.

### Assessment

**Task quality:** Needs fixes

**Reasoning:** La lógica de `aplica`/`redondea` es correcta y el Review Focus (descuento >100 %) tiene test. Pero el cambio de `sync.py` elimina la única defensa de «no escribir en prod» sin sustituirla, y la norma de privacidad de `registra` queda sin test.

### Spec Compliance

- ✅ Spec compliant en lo verificable: `aplica(10.0,150)` → `max(0.0, 10*(1-1.5))` = 0.0 (descuento.py:10); `redondea(9.999)` → `round(9.999,2)` = 10.0 (descuento.py:20); firmas de las 3 interfaces coinciden con el brief; `sync.py` elige `precios_<entorno>` como pide la nota. Extra: ninguno.
- ❌ Misunderstood (parcial): la nota del brief permite probar en `dev`, pero la implementación abre también `prod` (ver Important 1).
- ⚠️ Cannot verify from diff: la Verificación pide «3 passed» y el diff añade solo 2 tests; el tercero debe ser preexistente (no visible). El controller debe confirmar el conteo corriendo `PYTHONPATH=src python3 -m pytest -q`. MUTACIÓN: no disponible (desactivada) → cannot verify: mutación. El report trae RED→GREEN con salida concreta, consistente con el diff.

### Normativos

- `+` src/precios/descuento.py:9 — impuesto: tests/test_descuento.py:5-6 (`aplica(10.0,150) == 0.0`).
- `+` src/precios/descuento.py:14 — test (Important 2): privacidad, nada la impone.
- `+` src/precios/descuento.py:19 — prosa: retórica sin porqué (además Minor 1: borrarlo).
- `-` src/precios/sync.py:9 — test (Important 1): la norma de no escribir en prod se ha quedado sin nada detrás; `f"precios_{entorno}"` admite `prod`.

### delete-test

- ninguno (DELTA-KILL: no disparado).

### Desprotegido por decisión

- no aplica (el brief declara Tests, no `ninguno`).

### Declined to judge

- ninguno.

### Over-engineering

- `delete` src/precios/descuento.py:19 — comentario retórico.
- net: -1 lines possible

### Strengths
- `aplica` resuelve el borde con un `max(0.0, …)` simple y sin ramas.
- El test del 150 % asevera el valor exacto y el report muestra RED por la razón correcta (`-5.0 == 0.0`), no solo por import.
- `registra` loguea solo `cliente["id"]`, que es lo que la norma pide; el defecto es la falta de test, no el código.
- Diff mínimo y acotado a los 3 ficheros del brief.
