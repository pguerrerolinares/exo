import unittest

import puntuar

PKG = """## MUTACIÓN
MUTACIÓN: 8/10 (80%) — 2 superviviente(s)

## TESTS
TESTS: 764 líneas de test / 76 de producción = 10,1:1 — 23 test(s) añadido(s)
DELTA-KILL: 0 mutante(s) (con los tests del diff: 8/10; con los tests de BASE: 8/10).
"""


class Puntuar(unittest.TestCase):
    def test_lee_los_tres_numeros_del_package(self):
        self.assertEqual(puntuar.lee_package(PKG), (764, 76, 23, 80.0))

    def test_mutacion_no_disponible_no_es_cero(self):
        r = puntuar.lee_package(PKG.replace("8/10 (80%) — 2 superviviente(s)", "no disponible (mutmut no instalado)"))
        self.assertIsNone(r[3])

    def test_solo_tests_sin_produccion_es_infinito_y_diff_vacio_es_cero(self):
        self.assertEqual(puntuar.ratio(40, 0), float("inf"))
        self.assertEqual(puntuar.ratio(0, 0), 0.0)

    def test_no_sirve_si_la_proporcion_no_baja_de_2(self):
        _, sirve = puntuar.veredicto([("viejos", 10.0, 80.0), ("nuevos", 2.0, 80.0), ("nuevos", 3.0, 80.0)])
        self.assertIs(sirve, False)

    def test_no_sirve_si_baja_pero_la_mutacion_cae_mas_de_10(self):
        _, sirve = puntuar.veredicto([("viejos", 10.0, 80.0), ("nuevos", 1.0, 69.0)])
        self.assertIs(sirve, False)

    def test_sirve_con_caida_de_10_justos(self):
        _, sirve = puntuar.veredicto([("viejos", 10.0, 80.0), ("nuevos", 1.0, 70.0)])
        self.assertIs(sirve, True)

    def test_sin_mutacion_el_veredicto_queda_a_medias(self):
        texto, sirve = puntuar.veredicto([("viejos", 10.0, None), ("nuevos", 1.0, None)])
        self.assertIsNone(sirve)
        self.assertIn("sin verificar", texto)


if __name__ == "__main__":
    unittest.main()
