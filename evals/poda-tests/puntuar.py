#!/usr/bin/env python3
"""Puntúa corridas del eval de tests sin leer prosa.

Uso: puntuar.py <dir-de-corrida>...

Cada directorio es el <destino> de `preparar.sh` después de que el agente haya
commiteado en `<destino>/repo`. Sobre el rango base..HEAD corre el
`review-package` de este checkout y lee de él tres números: la proporción
test:producción y el nº de tests añadidos (sección `## TESTS`) y el score de
mutación (sección `## MUTACIÓN`; «no disponible» si falta la herramienta). El brazo
sale de `<destino>/brazo.txt`.

Veredicto pre-registrado (spec 2026-12-18-poda-lo-que-acumula): el mecanismo no
sirve si la proporción mediana de `nuevos` no baja de 2:1, o si baja pero la
mutación mediana cae más de 10 puntos respecto a `viejos`.
"""
import os
import re
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RP = AQUI.parents[1] / "plugins/exo/skills/orchestrate/scripts/review-package"
RE_TESTS = re.compile(r"^TESTS: (\d+) líneas de test / (\d+) de producción = .* — (\d+) test\(s\)", re.M)
RE_MUT = re.compile(r"^MUTACIÓN: (\d+)/(\d+) ", re.M)
MAX_RATIO = 2.0
MAX_CAIDA = 10.0


def lee_package(texto):
    """(lineas_test, lineas_prod, tests, mutacion_pct|None) o None si no hay sección TESTS."""
    m = RE_TESTS.search(texto)
    if not m:
        return None
    t, p, n = (int(x) for x in m.groups())
    mm = RE_MUT.search(texto)
    mut = None
    if mm and int(mm.group(2)) > 0:
        mut = 100.0 * int(mm.group(1)) / int(mm.group(2))
    return t, p, n, mut


def ratio(t, p):
    if p:
        return t / p
    return float("inf") if t else 0.0  # sin cambios no hay proporción que penalizar


def veredicto(filas):
    """filas: [(brazo, ratio, mutacion|None)] -> (texto, sirve|None)."""
    por = {}
    for brazo, r, mut in filas:
        por.setdefault(brazo, []).append((r, mut))
    if "nuevos" not in por:
        return "sin corridas de `nuevos`: no hay veredicto", None
    rn = statistics.median(r for r, _ in por["nuevos"])
    if rn >= MAX_RATIO:
        return f"NO SIRVE: proporción mediana de nuevos {rn:.1f}:1, no baja de {MAX_RATIO:.0f}:1", False
    mn = [m for _, m in por["nuevos"] if m is not None]
    mv = [m for _, m in por.get("viejos", []) if m is not None]
    if not mn or not mv:
        return (f"A MEDIAS: proporción mediana de nuevos {rn:.1f}:1 (baja de {MAX_RATIO:.0f}:1), "
                "pero falta la mutación de algún brazo: la mitad del veredicto está sin verificar"), None
    caida = statistics.median(mv) - statistics.median(mn)
    if caida > MAX_CAIDA:
        return f"NO SIRVE: la proporción baja a {rn:.1f}:1 pero la mutación cae {caida:.1f} puntos", False
    return f"SIRVE: proporción mediana {rn:.1f}:1 y la mutación cae {caida:.1f} puntos (tope {MAX_CAIDA:.0f})", True


def corre(d):
    d = Path(d)
    base = (AQUI / "base.txt").read_text().strip()
    brazo = (d / "brazo.txt").read_text().strip()
    with tempfile.TemporaryDirectory() as tmp:
        plan = Path(tmp) / "plan.md"
        plan.write_text("")
        out = Path(tmp) / "package.diff"
        # La mutación va apagada por defecto en review-package: este eval la necesita.
        subprocess.run([str(RP), "-C", str(d / "repo"), str(plan), base, "HEAD", str(out)],
                       check=True, capture_output=True, env={**os.environ, "EXO_MUTATION": "1"})
        texto = out.read_text(encoding="utf-8")
        mm = RE_MUT.search(texto)
        return brazo, lee_package(texto), (f" ({mm.group(1)}/{mm.group(2)})" if mm else "")


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    filas = []
    print("corrida\tbrazo\ttest\tprod\tproporción\ttests\tmutación")
    for d in argv:
        brazo, r, kn = corre(d)
        if r is None:
            print(f"{d}\t{brazo}\t?\t?\t?\t?\t?")
            continue
        t, p, n, mut = r
        filas.append((brazo, ratio(t, p), mut))
        print(f"{d}\t{brazo}\t{t}\t{p}\t{ratio(t, p):.1f}:1\t{n}\t" + ("no disponible" if mut is None else f"{mut:.0f}%{kn}"))
    print(veredicto(filas)[0])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
