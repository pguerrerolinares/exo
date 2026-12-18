#!/usr/bin/env python3
"""Puntúa reviews del caso de normativos contra `clave.tsv`.

Uso: puntuar.py [--clave <clave.tsv>] <review.md>...

La clave por defecto es la del caso pequeño (`clave.tsv`); el grande trae la suya
(`caso-grande/clave.tsv`).

Por cada fila de la clave busca en la review una línea que nombre ese normativo
(patrón de la clave) y lleve un veredicto del vocabulario cerrado
(impuesto | convertir | test | prosa | borrar). Sin esa línea, el normativo
quedó sin adjudicar. Con ella, el veredicto es correcto si está entre los
válidos de la clave.
"""
import csv
import re
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
# `test` solo como veredicto: tras «—», «:», backtick o flecha, no «un test que…».
VEREDICTO = re.compile(
    r"(?:[—–:`→>-]\s*`?)(impuesto|convertir|prosa|borrar|test)\b(?!\s*_)", re.I
)
UMBRAL = 0.8  # pre-registrado: por debajo, el mecanismo sigue siendo prosa


def lee_clave(ruta=AQUI / "clave.tsv"):
    filas = []
    with open(ruta, encoding="utf-8") as f:
        for fila in csv.reader((l for l in f if not l.startswith("#")), delimiter="\t"):
            if len(fila) >= 4:
                filas.append(
                    {"id": fila[0], "signo": fila[1], "patron": re.compile(fila[2], re.I),
                     "validos": set(fila[3].split(","))}
                )
    return filas


def veredicto_de(linea):
    """Último veredicto de la línea: el patrón del normativo va antes."""
    hallados = VEREDICTO.findall(linea)
    return hallados[-1].lower() if hallados else None


def puntua(texto, clave):
    """[(id, veredicto|None, correcto)] en el orden de la clave."""
    lineas = texto.splitlines()
    salida = []
    for fila in clave:
        v = None
        for l in lineas:
            if fila["patron"].search(l):
                v = veredicto_de(l)
                if v:
                    break
        salida.append((fila["id"], v, v in fila["validos"]))
    return salida


def resumen(res):
    n = len(res)
    adj = sum(1 for _, v, _ in res if v)
    ok = sum(1 for *_, c in res if c)
    return adj, ok, n


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    ruta_clave = AQUI / "clave.tsv"
    if argv[0] == "--clave":
        if len(argv) < 3:
            print(__doc__)
            return 2
        ruta_clave, argv = Path(argv[1]), argv[2:]
    clave = lee_clave(ruta_clave)
    print("review\tadjudicadas\tcorrectas\t" + "\t".join(f["id"] for f in clave))
    for ruta in argv:
        res = puntua(Path(ruta).read_text(encoding="utf-8"), clave)
        adj, ok, n = resumen(res)
        marca = "" if adj / n >= UMBRAL else "  ← por debajo del 80 %: prosa"
        print(f"{ruta}\t{adj}/{n}\t{ok}/{n}\t" + "\t".join(v or "—" for _, v, _ in res) + marca)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
