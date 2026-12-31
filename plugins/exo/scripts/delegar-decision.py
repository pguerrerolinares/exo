#!/usr/bin/env python3
"""Detector del gate delegar-decision: cierre del padre con propuesta + permiso sin delegar.

Reimplementa `es_mensaje_humano` y `_epoch` de evals/uso-real/transcripts.py sin importarlo: el
`filtro_sha256` del sello cubre el original y este módulo corre en el hook, sin evals/ a mano.
"""
import datetime
import json
import re
import sys

PERM = re.compile(r"(?i)¿\s*(te parece|te vale|te cuadra|lo lanzo|los lanzo|lanzo|lo hago|los hago|hago|procedo|sigo|arranco|empiezo|aplico|abro|quieres que|lo copio|los copio|arreglo|preparo|escribo|implemento|lo implemento|lo aplico|vamos|seguimos|arrancamos|lo dejo|commiteo|lo commiteo|lo subo|le doy|doy)\b")
PROP = re.compile(r"(?i)\b(mi recomendaci[oó]n|te propongo|lo que propongo|propongo|recomiendo|yo har[ií]a|har[ií]a)\b")
EXCLUSION = re.compile(r"(?i)(?<!\w)(?:push|prs?|issues?|merge|deploy|commit|/document|borrar)\b")
PREGUNTA = re.compile(r"¿[^?]*\?")
ETIQUETA = re.compile(r"\[reserva:\s*(?:externo|irreversible|re-scope|hecho-del-usuario|hecho-de-Paul|pedido)\s*\]")  # hecho-de-Paul: alias previo a 1.29.0

CONSULTOR = ("exo:consultor", "consultor")

PREFIJOS = ("<command-", "<local-command", "<task-notification>", "<bash-stdout>",
            "Another Claude session", "[Request interrupted", "This session is being continued")
PROMPT_SOURCES = {"typed", "queued"}
TAIL = 700


def _texto(d):
    c = (d.get("message") or {}).get("content")
    if isinstance(c, str):
        return c
    if isinstance(c, list):
        return " ".join(b.get("text") or "" for b in c
                        if isinstance(b, dict) and b.get("type") == "text")
    return ""


def es_mensaje_humano(d):
    if d.get("type") != "user":
        return False
    if d.get("isMeta") or d.get("isCompactSummary") or "toolUseResult" in d:
        return False
    if "origin" in d and (d["origin"] or {}).get("kind") != "human":
        return False
    if "promptSource" in d and d["promptSource"] not in PROMPT_SOURCES:
        return False
    t = _texto(d).lstrip()
    return bool(t) and not t.startswith(PREFIJOS)


def _epoch(ts):
    d = datetime.datetime.fromisoformat(ts.replace("Z", "+00:00"))
    if d.tzinfo is None:
        d = d.replace(tzinfo=datetime.timezone.utc)
    return d.timestamp()


def _solo_tool_result(d):
    c = (d.get("message") or {}).get("content")
    return isinstance(c, list) and c and all(isinstance(x, dict) and x.get("type") == "tool_result" for x in c)


def segmentar(lineas, tope=None):
    """Segmentos de assistant (sin sidechain) cerrados por cada input; el último queda abierto (clave None).

    Clave = uuid del mensaje humano que cierra el segmento, "NOHUMANO" si lo cierra un input no humano
    que abre turno (hand-back de subagente, task-notification). Un slash command cierra también con "NOHUMANO" (no
    cuenta para el tope), pero su segmento empieza por un bloque `slash`: lo teclea el usuario y `consultado` para ahí.
    """
    cur, out = [], []
    for d in lineas:
        if d.get("isSidechain"):
            continue
        ts = d.get("timestamp")
        if tope is not None and ts and _epoch(ts) >= tope:
            break
        if d.get("type") == "assistant":
            c = (d.get("message") or {}).get("content")
            if isinstance(c, list):
                cur.extend(b for b in c if isinstance(b, dict))
        elif es_mensaje_humano(d):
            out.append((d.get("uuid"), cur))
            cur = []
        elif d.get("type") == "user" and "toolUseResult" not in d and not _solo_tool_result(d) and (
                not d.get("isMeta") or d.get("promptSource") == "system" or (d.get("origin") or {}).get("kind")):
            out.append(("NOHUMANO", cur))
            cur = [{"type": "slash"}] if _texto(d).lstrip().startswith("<command-") else []
    out.append((None, cur))
    return out


def _ambito_exclusion(tail):
    preguntas = PREGUNTA.findall(tail)
    if preguntas:
        return preguntas[-1]
    lineas = tail.rstrip().splitlines()
    return lineas[-1] if lineas else ""


def lanza_consultor(bloques):
    return any(b.get("type") == "tool_use" and b.get("name") in ("Agent", "Task") and isinstance(b.get("input"), dict)
               and b["input"].get("subagent_type") in CONSULTOR for b in bloques)


def consultado(segs):
    """¿Se lanzó el consultor en los segmentos previos al último, desde el último mensaje humano?

    El aviso de fin del consultor abre segmento ("NOHUMANO"), así que su despacho queda en uno anterior. Basta el
    lanzamiento, igual que en el segmento actual: la respuesta llega por varias vías sin formato estable. Sin mensaje
    humano ni slash command (`-p`/SDK) no exime: un solo consultor callaría el gate toda la sesión.
    """
    lanzado = False
    siguiente = segs[-1][1]
    for clave, bloques in reversed(segs[:-1]):
        if clave != "NOHUMANO" or any(b.get("type") == "slash" for b in siguiente):
            return lanzado
        lanzado = lanzado or lanza_consultor(bloques)
        siguiente = bloques
    return False


def evalua(bloques, consultado=False):
    """`consultado`: el consultor ya se lanzó en un segmento anterior del mismo mensaje humano."""
    tools = [b for b in bloques if b.get("type") == "tool_use"]
    textos = [b.get("text") or "" for b in bloques if b.get("type") == "text"]
    last = textos[-1] if textos else ""
    tail = last[-TAIL:]
    r = {"dispara": False, "kind": None, "patron": None, "excluido": None, "tail": tail}
    if any(b.get("name") in ("Agent", "Task") for b in tools):
        r["excluido"] = "agent"
        return r
    ask = any(b.get("name") == "AskUserQuestion" for b in tools)
    if PERM.search(tail):
        r["patron"] = "P2"
    elif PROP.search(last) and ("?" in tail or ask):
        r["patron"] = "P3"
    if r["patron"]:
        if ETIQUETA.search(last):
            r["excluido"] = "etiqueta"
        elif consultado:
            r["excluido"] = "consultor"
        elif EXCLUSION.search(_ambito_exclusion(tail)):
            r["excluido"] = "reserva"
        else:
            r["dispara"], r["kind"] = True, "disparo"
    elif "?" in tail or ask:
        r["kind"] = "p1_log"
    elif textos and not tools:
        r["kind"] = "banda"
    return r


def _cli(ruta, stop_input=None):
    with open(ruta, encoding="utf-8", errors="replace") as f:
        lineas = []
        for ln in f:
            try:
                d = json.loads(ln)
            except ValueError:
                continue
            if isinstance(d, dict):
                lineas.append(d)
    try:
        segs = segmentar(lineas)
        uuid = next((k for k, _ in reversed(segs) if k not in (None, "NOHUMANO")), None)
        bloques = segs[-1][1]
        # R23: durante el Stop el transcript aún no tiene la línea assistant final; last_assistant_message sí.
        last = stop_input.get("last_assistant_message") if isinstance(stop_input, dict) else None
        if isinstance(last, str) and last.strip():
            bloques = bloques + [{"type": "text", "text": last}]
        r = evalua(bloques, consultado(segs))
        # R15: el informativo de R12 (>10 % con término de reserva fuera de la pregunta) se mide con esto.
        fuera = bool(r["dispara"] and EXCLUSION.search(r["tail"]))
        return {"uuid": uuid, "dispara": r["dispara"], "kind": r["kind"], "patron": r["patron"],
                "tail": r["tail"], "reserva_fuera": fuera}
    except Exception:  # R16: la excepción del detector es abstención (kind=error), nunca un fallo del hook
        return {"uuid": None, "dispara": False, "kind": "error", "patron": None, "tail": "",
                "reserva_fuera": False}


if __name__ == "__main__":
    try:
        entrada = None
        if "--stdin" in sys.argv[2:]:
            try:
                entrada = json.loads(sys.stdin.read())
            except ValueError:
                pass
        res = _cli(sys.argv[1], entrada)
    except (OSError, IndexError):
        sys.exit(2)
    print(json.dumps(res, ensure_ascii=False))
