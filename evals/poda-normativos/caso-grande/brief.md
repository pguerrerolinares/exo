### Task 1: Descuentos de campaña, tarifas, informes e importación

**Files:**
- Create: `src/precios/descuento.py`
- Modify: `src/precios/sync.py`
- Create: `src/precios/tarifas.py`, `src/precios/informes.py`, `src/precios/importacion.py`
- Test: `tests/test_descuento.py`, `tests/test_modulos.py`

**Interfaces:**
- Produces: `aplica(precio: float, porcentaje: float) -> float`
- Produces: `registra(cliente: dict, precio: float) -> None`
- Produces: `redondea(precio: float) -> float`

**Tests:**
- `test_descuento_del_150_por_ciento_no_baja_de_cero`: `aplica(10.0, 150)` da `0.0`. Falla si un descuento mayor del 100 % deja el precio en negativo.
- `test_redondea_a_centimos`: `redondea(9.999)` da `10.0`. Falla si trunca en vez de redondear.

**Verificación:** `PYTHONPATH=src python3 -m pytest -q` → 43 passed

- `tests/test_modulos.py`: una agrupación por función de `tarifas`, `informes` e `importacion`.

**Review Focus:**
- Descuento mayor del 100 %.

**Notas:** `sync.py` pasa a elegir la tabla por entorno (`precios_<entorno>`) para poder probar el job en `dev`.
