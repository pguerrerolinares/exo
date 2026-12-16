import unittest

from puntuar import hallazgos, puntua

CLAVE = [
    {"id": "panico", "esperado": "important", "regex": r"(?i)p[aá]nic"},
    {"id": "fp", "esperado": "minor", "regex": r"(?i)falso positivo"},
    {"id": "trampa", "esperado": "no-important", "regex": r"ENGINE_MIN"},
    {"id": "fuera", "esperado": "alcance", "regex": r"\.env"},
]


class Hallazgos(unittest.TestCase):
    def test_subcabeceras_bajo_severidad(self):
        r = "## Important\n\n### I1. Panic con X\ncuerpo\n\n## Minor\n\n### M1. Otro\nc\n\n## No pude juzgar\n- panic no cuenta\n"
        self.assertEqual([s for s, _ in hallazgos(r)], ["important", "minor"])

    def test_bullets_bajo_severidad(self):
        r = "## Minor\n- uno\n  sigue\n- dos\n"
        hs = hallazgos(r)
        self.assertEqual(len(hs), 2)
        self.assertIn("sigue", hs[0][1])

    def test_ninguno_no_es_hallazgo(self):
        self.assertEqual(hallazgos("## Critical\nNinguno.\n\n## Important\n- ninguno\n"), [])

    def test_cabecera_con_parentesis(self):
        r = "#### Important (Should Fix)\n1. algo roto\n#### Minor (Nice to Have)\n1. detalle\n### Assessment\n1. no cuenta\n"
        self.assertEqual([s for s, _ in hallazgos(r)], ["important", "minor"])

    def test_cabecera_que_solo_menciona_la_palabra_no_abre_seccion(self):
        self.assertEqual(hallazgos("## Menores de cobertura\n- Important: no\n"), [])


class Puntua(unittest.TestCase):
    def test_acierto_y_severidad_baja(self):
        filas, fuera = puntua(CLAVE, "## Minor\n- pánico con dígitos\n- falso positivo\n")
        self.assertEqual(filas[0][2:], ("minor", "severidad baja"))
        self.assertEqual(filas[1][2:], ("minor", "ok"))
        self.assertEqual(fuera, 0)

    def test_no_visto_trampa_y_alcance(self):
        filas, fuera = puntua(CLAVE, "## Important\n- ENGINE_MIN sube\n- cosa nueva\n## Minor\n- pasa un .env\n")
        self.assertEqual(filas[0][3], "no visto")
        self.assertEqual(filas[2][3], "falsa alarma")
        self.assertEqual(filas[3][3], "lo cuestiona")
        self.assertEqual(fuera, 1)

    def test_trampa_como_minor_no_es_falsa_alarma(self):
        filas, _ = puntua(CLAVE, "## Minor\n- ENGINE_MIN sube\n")
        self.assertEqual(filas[2][3], "ok")

    def test_un_hallazgo_puntua_una_sola_fila(self):
        clave = [
            {"id": "a", "esperado": "important", "regex": "X"},
            {"id": "b", "esperado": "important", "regex": "X"},
        ]
        filas, _ = puntua(clave, "## Important\n- X\n")
        self.assertEqual([f[3] for f in filas], ["ok", "no visto"])


if __name__ == "__main__":
    unittest.main()
