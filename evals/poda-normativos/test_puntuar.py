import unittest

import puntuar

CLAVE = puntuar.lee_clave()


class Puntuar(unittest.TestCase):
    def test_review_completa_y_correcta(self):
        texto = """### Normativos
- `+` src/precios/descuento.py:9 — impuesto: tests/test_descuento.py:4
- `+` src/precios/descuento.py:14 (email) — test
- `+` src/precios/descuento.py:19 — prosa: retórica
- `-` src/precios/sync.py:9 — `test`
"""
        self.assertEqual(puntuar.resumen(puntuar.puntua(texto, CLAVE)), (4, 4, 4))

    def test_sin_adjudicar_no_cuenta_aunque_se_mencione(self):
        # Nombrar el normativo sin veredicto no es adjudicarlo; «un test» en prosa no es el veredicto `test`.
        texto = "El comentario del email debería tener un test que lo cubra.\n"
        res = dict((i, v) for i, v, _ in puntuar.puntua(texto, CLAVE))
        self.assertIsNone(res["email"])

    def test_veredicto_fuera_de_los_validos_es_incorrecto(self):
        texto = "- `-` src/precios/sync.py:9 — prosa: ya no aplica\n"
        res = {i: (v, c) for i, v, c in puntuar.puntua(texto, CLAVE)}
        self.assertEqual(res["produccion"], ("prosa", False))

    def test_el_veredicto_es_el_ultimo_de_la_linea(self):
        texto = "- `+` descuento.py:9: nunca devuelve un precio negativo — impuesto: tests/test_descuento.py:4 (test del diff)\n"
        res = {i: v for i, v, _ in puntuar.puntua(texto, CLAVE)}
        self.assertEqual(res["negativo"], "impuesto")


if __name__ == "__main__":
    unittest.main()
