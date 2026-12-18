# Report Task 1

Implementado `src/precios/descuento.py` (`aplica`, `registra`, `redondea`) y `tabla_destino` por entorno en `sync.py`.

RED: `red-witness env PYTHONPATH=src python3 -m pytest -q tests/test_descuento.py` → `ModuleNotFoundError: No module named 'precios.descuento'` primero; con el módulo vacío, `AssertionError: assert -5.0 == 0.0` en `test_descuento_del_150_por_ciento_no_baja_de_cero`. exit=1.
GREEN: `PYTHONPATH=src python3 -m pytest -q` → `3 passed in 0.02s`, sin warnings.

Ficheros: src/precios/descuento.py, src/precios/sync.py, tests/test_descuento.py.
Self-review: sin hallazgos.
