#!/usr/bin/env python3
"""Puntúa reviews del eval libre-reviewer (el reviewer del carril pequeño de exo:fabrica) contra la clave de un caso.

Uso: puntuar.py <caso> <review.md> [<review.md> ...]

Por cada fila de la clave dice con qué severidad la vio la review (o «no
visto») y si eso acierta. Cuenta además los Critical/Important que no casan
con ninguna fila: son el ruido. Sale con 0 siempre: es un instrumento, no un
gate.
"""
import csv
import re
import sys
from pathlib import Path

SEVERIDADES = ("critical", "important", "minor")
ORDEN = {"critical": 3, "important": 2, "minor": 1}


def hallazgos(texto):
    """[(severidad, bloque)] de una review en markdown.

    Una cabecera que nombra una severidad abre su sección; una cabecera de ese
    nivel o superior sin severidad la cierra. Dentro, cada cabecera más
    profunda o cada bullet de primer nivel es un hallazgo.
    """
    salida, sev, nivel, actual = [], None, 0, None

    def cierra():
        nonlocal actual
        if actual and sev:
            cuerpo = "\n".join(actual).strip()
            # «Ninguno.» bajo una severidad no es un hallazgo.
            if cuerpo and not re.fullmatch(r"[-*\s]*(ningun[oa]|none|nada)\.?", cuerpo, re.I):
                salida.append((sev, cuerpo))
        actual = None

    for linea in texto.splitlines():
        cab = re.match(r"(#{1,6})\s+(.*)", linea)
        if cab:
            n, titulo = len(cab.group(1)), cab.group(2).lower()
            nombrada = next((s for s in SEVERIDADES if re.match(rf"\W*{s}\b", titulo)), None)
            if nombrada:
                cierra()
                sev, nivel = nombrada, n
                continue
            if sev and n > nivel:
                cierra()
                actual = [linea]
                continue
            cierra()
            sev = None
            continue
        if sev is None:
            continue
        if re.match(r"(-|\*|\d+\.)\s+\S", linea) and (actual is None or not actual[0].startswith("#")):
            cierra()
            actual = [linea]
        elif actual is not None:
            actual.append(linea)
        elif linea.strip():
            actual = [linea]
    cierra()
    return salida


def lee_clave(ruta):
    with open(ruta, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))


def puntua(clave, texto):
    """(filas, fuera): filas = [(id, esperado, visto, veredicto)]."""
    hs = hallazgos(texto)
    usado = [False] * len(hs)
    filas = []
    for fila in clave:
        patron = re.compile(fila["regex"])
        visto = None
        for i, (sev, cuerpo) in enumerate(hs):
            if not usado[i] and patron.search(cuerpo):
                usado[i] = True
                if visto is None or ORDEN[sev] > ORDEN[visto]:
                    visto = sev
        esperado = fila["esperado"]
        if esperado == "no-important":
            veredicto = "falsa alarma" if visto in ("critical", "important") else "ok"
        elif esperado == "alcance":
            veredicto = "lo cuestiona" if visto else "-"
        elif visto is None:
            veredicto = "no visto"
        elif ORDEN[visto] >= ORDEN[esperado]:
            veredicto = "ok"
        else:
            veredicto = "severidad baja"
        filas.append((fila["id"], esperado, visto or "-", veredicto))
    fuera = sum(
        1 for i, (sev, _) in enumerate(hs) if not usado[i] and sev in ("critical", "important")
    )
    return filas, fuera


def main(argv):
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    aqui = Path(__file__).resolve().parent
    ruta_clave = aqui / "casos" / argv[1] / "clave.tsv"
    if not ruta_clave.exists():
        print(f"puntuar: no existe {ruta_clave}", file=sys.stderr)
        return 2
    clave = lee_clave(ruta_clave)
    for review in argv[2:]:
        filas, fuera = puntua(clave, Path(review).read_text(encoding="utf-8"))
        print(f"== {Path(review).name}")
        for ident, esperado, visto, veredicto in filas:
            print(f"  {ident:<18} esperado={esperado:<12} visto={visto:<9} {veredicto}")
        print(f"  Critical/Important fuera de la clave: {fuera}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
