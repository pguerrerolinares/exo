#!/usr/bin/env python3
"""Mide si el agente consulta la KB (spec 2026-12-02-kb-uso-forzado §3.5). Solo lectura.

Fuentes: reflex-log.jsonl y sessions/claude-*.jsonl bajo el state dir
(EXO_STATE_DIR o ~/.exo/state); el entrypoint sale de las primeras líneas del
transcript ~/.claude/projects/*/<session_id>.jsonl (CLAUDE_PROJECTS_DIR lo
sobrescribe). Una consulta en el journal es `exo search|targets|recall --query`
por Bash/PowerShell; el Read bajo la KB no se ve desde aquí (el journal no
conoce la raíz), así que `consulto_antes` se apoya en `search-first-ok via=`.
"""
import argparse
import collections
import json
import os
import re
import sys

# Copia de BUSQUEDA_PATRON (engine/src/hook/guards/search_first.rs, la fuente de verdad);
# un test del engine falla si divergen.
BUSQUEDA_PATRON = r"(^|[;&|/\s])exo(\.exe)?\s+(search|targets|recall\s[^;&|]*--query)(\s|=|$)"
BUSQUEDA = re.compile(BUSQUEDA_PATRON)
ACTUA = {"Agent", "Task", "Edit", "Write", "NotebookEdit"}
LINEAS_TRANSCRIPT = 40


def jsonl(ruta):
    try:
        with open(ruta, encoding="utf-8", errors="replace") as f:
            for linea in f:
                try:
                    o = json.loads(linea)
                except ValueError:
                    continue  # escritura concurrente mezclada
                if isinstance(o, dict):
                    yield o
    except OSError:
        return


def estado_dir():
    return os.environ.get("EXO_STATE_DIR") or os.path.join(os.path.expanduser("~"), ".exo", "state")


def indice_transcripts():
    raiz = os.environ.get("CLAUDE_PROJECTS_DIR") or os.path.join(os.path.expanduser("~"), ".claude", "projects")
    idx = {}
    try:
        for d in os.scandir(raiz):
            if not d.is_dir():
                continue
            try:
                for f in os.scandir(d.path):
                    if f.name.endswith(".jsonl"):
                        idx[f.name[:-6]] = f.path
            except OSError:
                pass
    except OSError:
        pass
    return idx


def entrypoint(ruta):
    if not ruta:
        return "desconocido"
    try:
        with open(ruta, encoding="utf-8", errors="replace") as f:
            for _, linea in zip(range(LINEAS_TRANSCRIPT), f):
                m = re.search(r'"entrypoint":"([^"]*)"', linea)
                if m:
                    return m.group(1)
    except OSError:
        pass
    return "desconocido"


def recoge(estado):
    ses = collections.defaultdict(lambda: {"ev": [], "jr": []})
    for o in jsonl(os.path.join(estado, "reflex-log.jsonl")):
        sid = o.get("session_id")
        if sid and str(o.get("reflex", "")).startswith(("search-first", "kb-", "mapa-")):
            ses[sid]["ev"].append(o)
    sd = os.path.join(estado, "sessions")
    try:
        nombres = sorted(os.listdir(sd))
    except OSError:
        nombres = []
    for n in nombres:
        if n.startswith("claude-") and n.endswith(".jsonl"):
            sid = n[len("claude-"):-6]
            ses[sid]["jr"] = list(jsonl(os.path.join(sd, n)))
    return ses


def clasifica(d):
    ev, jr = d["ev"], d["jr"]
    nombre = lambda e: e.get("reflex")
    piezas = "pre"
    for e in ev:
        if nombre(e) == "kb-piezas":
            kv = dict(p.split("=", 1) for p in str(e.get("payload", "")).split() if "=" in p)
            on = [k for k in ("mapa", "compromiso", "bloqueo") if kv.get(k) == "1"]
            piezas = "+".join(on) if on else "ninguna"
            break
    comp = sum(1 for e in ev if nombre(e) == "kb-compromiso" and not str(e.get("payload", "")).startswith("omitido="))
    aviso = [e for e in ev if nombre(e) == "search-first"]
    deny = [e for e in ev if nombre(e) == "search-first-deny"]
    ok = [e for e in ev if nombre(e) == "search-first-ok"]
    sf = aviso + deny + ok

    busquedas = [r["ts"] for r in jr if r.get("kind") == "tool" and r.get("tool") in ("Bash", "PowerShell")
                 and BUSQUEDA.search(str(r.get("cmd", ""))) and r.get("ts")]
    acts = [r["ts"] for r in jr if r.get("kind") == "tool" and r.get("tool") in ACTUA
            and not r.get("agent_id") and r.get("ts")]
    primera = min(acts) if acts else None
    if primera is None and sf:
        primera = min(e["ts"] for e in sf if e.get("ts")) if any(e.get("ts") for e in sf) else None
    if primera is None and not sf:
        return None  # sesión que nunca llegó a actuar: no entra en la tabla

    antes = bool(ok) or (not sf and primera is not None and any(t < primera for t in busquedas))
    corte = min((e["ts"] for e in aviso + deny if e.get("ts")), default=primera)
    despues = (not antes) and corte is not None and any(t > corte for t in busquedas)
    ts = [e["ts"] for e in ev if e.get("ts")] + [r["ts"] for r in jr if r.get("ts")]
    return {
        "piezas": piezas, "antes": antes, "aviso": bool(aviso), "deny": bool(deny),
        "despues": despues, "nunca": not antes and not despues,
        "compromisos": comp, "inicio": min(ts) if ts else "",
    }


def agrega(filas):
    claves = ("sesiones", "antes", "aviso", "deny", "despues", "nunca", "compromisos", "antes_sin_deny")
    t = dict.fromkeys(claves, 0)
    for f in filas:
        t["sesiones"] += 1
        for k in ("antes", "aviso", "deny", "despues", "nunca"):
            t[k] += int(f[k])
        t["compromisos"] += f["compromisos"]
        t["antes_sin_deny"] += int(f["antes"] and not f["deny"])
    t["pct_antes_sin_deny"] = round(100.0 * t["antes_sin_deny"] / t["sesiones"], 1) if t["sesiones"] else 0.0
    return t


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--desde", metavar="AAAA-MM-DD", help="solo sesiones cuyo primer evento es de esa fecha en adelante")
    ap.add_argument("--json", action="store_true", help="salida JSON en vez de tabla")
    a = ap.parse_args()
    if a.desde and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", a.desde):
        ap.error("--desde espera AAAA-MM-DD")

    idx = indice_transcripts()
    grupos = collections.defaultdict(list)
    todas = []
    for sid, d in recoge(estado_dir()).items():
        c = clasifica(d)
        if c is None or (a.desde and c["inicio"][:10] < a.desde):
            continue
        c["entrypoint"] = entrypoint(idx.get(sid))
        grupos[(c["entrypoint"], c["piezas"])].append(c)
        todas.append(c)

    filas = [{"entrypoint": k[0], "piezas": k[1], **agrega(v)} for k, v in sorted(grupos.items())]
    total = agrega(todas)
    if a.json:
        json.dump({"filas": filas, "total": total}, sys.stdout, ensure_ascii=False, indent=2)
        print()
        return
    cab = ["entrypoint", "piezas", "ses", "antes", "aviso", "deny", "despues", "nunca", "compr", "%antes-sin-deny"]
    tab = [cab] + [[f["entrypoint"], f["piezas"], f["sesiones"], f["antes"], f["aviso"], f["deny"], f["despues"],
                    f["nunca"], f["compromisos"], f'{f["pct_antes_sin_deny"]:.1f}'] for f in filas]
    tab.append(["TOTAL", "", total["sesiones"], total["antes"], total["aviso"], total["deny"], total["despues"],
                total["nunca"], total["compromisos"], f'{total["pct_antes_sin_deny"]:.1f}'])
    w = [max(len(str(r[i])) for r in tab) for i in range(len(cab))]
    for i, r in enumerate(tab):
        print("  ".join(str(c).ljust(w[j]) if j < 2 else str(c).rjust(w[j]) for j, c in enumerate(r)))
        if i == 0:
            print("  ".join("-" * x for x in w))
    print(f'\nExito (spec 3.5): {total["pct_antes_sin_deny"]:.1f}% de sesiones consultaron antes sin pasar por el deny (objetivo >= 50%).')


if __name__ == "__main__":
    main()
