#!/usr/bin/env python3
"""Desglose del consumo de tokens de Claude Code a partir de los transcripts locales. Solo lectura.

Fuente: ~/.claude/projects/**/*.jsonl (CLAUDE_PROJECTS_DIR lo sobrescribe). Cada
respuesta del modelo se cuenta una vez, deduplicada por message.id + requestId,
porque el transcript repite el usage en cada bloque de contenido. Total =
input + output + cache_creation + cache_read.

Lo que no ve: sesiones en la nube, otras máquinas y claude.ai. Los porcentajes
del plan sí las cuentan, y no pesan igual la caché que el output.

Ejes (--por, repetible):
  dia        por día local
  proyecto   por cwd de la sesión; worktrees y subcarpetas se suman a su repo
  modelo     por modelo
  fabrica    sesiones con exo:factory (skill o Workflow fabrica-*) frente al resto
  sesiones   las sesiones más caras
  rol        agentes de Workflow por rol (prefijo de la etiqueta hasta ':')
  rol-modelo agentes de Workflow por rol y modelo
  runs       ejecuciones de Workflow por nombre (agentes y tokens por ejecución)
  contexto   agentes de Workflow: prefijo fijo frente a contexto que crece

El `totalTokens` que guarda cada wf_*.json no cuenta la caché: aquí el coste de
un Workflow sale de sumar subagents/workflows/<runId>/agent-*.jsonl.
"""
import argparse
import collections
import datetime as dt
import glob
import json
import os
import statistics as st
import sys
import tempfile

CAMPOS = ('input_tokens', 'output_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens')
WORKTREE = ('/.claude/worktrees/', '/.worktrees/')


def lineas(ruta):
    try:
        with open(ruta, errors='ignore') as f:
            for l in f:
                try:
                    yield json.loads(l)
                except ValueError:
                    continue  # línea a medio escribir
    except OSError:
        return


def respuestas(ruta, vistos, desde, hasta):
    """Una fila por respuesta del modelo dentro de [desde, hasta)."""
    for d in lineas(ruta):
        m = d.get('message')
        if d.get('type') != 'assistant' or not isinstance(m, dict):
            continue
        u = m.get('usage')
        if not u or m.get('model') == '<synthetic>':
            continue
        clave = (m.get('id'), d.get('requestId'))
        if clave in vistos:
            continue
        vistos.add(clave)
        try:
            ts = dt.datetime.fromisoformat(d['timestamp'].replace('Z', '+00:00')).astimezone()
        except (KeyError, ValueError):
            continue
        if ts < desde or (hasta and ts >= hasta):
            continue
        v = [int(u.get(c) or 0) for c in CAMPOS]
        yield {'ts': ts, 'modelo': m.get('model', '?').replace('claude-', ''), 'v': v, 'total': sum(v),
               'sid': d.get('sessionId'), 'cwd': d.get('cwd'), 'sub': bool(d.get('isSidechain'))}


def usa_fabrica(d):
    m = d.get('message')
    c = m.get('content') if isinstance(m, dict) else None
    textos = [c] if isinstance(c, str) else []
    for b in c if isinstance(c, list) else []:
        if b.get('type') == 'tool_use' and b.get('name') == 'Skill' and any(n in str((b.get('input') or {}).get('skill', '')) for n in ('fabrica', 'factory')):
            return True
        if b.get('type') == 'text':
            textos.append(b.get('text', ''))
    return any('<command-name>' in t and ('fabrica' in t or 'factory' in t) for t in textos)


def repo_de(cwd, home):
    p = (cwd or '?').replace(home, '~', 1)
    if p.startswith(tempfile.gettempdir() + os.sep):
        return '(temporal)'
    for marca in WORKTREE:
        if marca in p:
            p = p.split(marca)[0]
    return p


def plegar(proyectos):
    """Suma cada subcarpeta a la carpeta más corta que la contiene."""
    raices = sorted(proyectos, key=len)
    destino = {}
    for p in raices:
        destino[p] = next((r for r in raices if r != p and (p.startswith(r.rstrip('/') + '/')) and r not in ('~', '/')), p)
    return destino


def cargar(base, desde, hasta, filtro):
    home = os.path.expanduser('~')
    vistos = set()
    filas = []
    sesiones = collections.defaultdict(lambda: {'fab': False, 'cwd': None})
    for ruta in glob.glob(os.path.join(base, '**', '*.jsonl'), recursive=True):
        try:
            if os.path.getmtime(ruta) < desde.timestamp():
                continue
        except OSError:
            continue
        es_sub = os.sep + 'subagents' + os.sep in ruta
        if not es_sub:
            for d in lineas(ruta):
                sid = d.get('sessionId')
                if sid and usa_fabrica(d):
                    sesiones[sid]['fab'] = True
        for r in respuestas(ruta, vistos, desde, hasta):
            r['sub'] = r['sub'] or es_sub
            filas.append(r)
            s = sesiones[r['sid']]
            if s['cwd'] is None and r['cwd']:
                s['cwd'] = r['cwd']

    runs, agentes = [], []
    for wf in glob.glob(os.path.join(base, '*', '*', 'workflows', 'wf_*.json')):
        try:
            w = json.load(open(wf))
        except (OSError, ValueError):
            continue
        nombre = w.get('workflowName') or '?'
        inicio = (w.get('startTime') or 0) / 1000
        if inicio < desde.timestamp() or (hasta and inicio >= hasta.timestamp()):
            continue
        sdir = os.path.dirname(os.path.dirname(wf))
        if 'fabrica' in nombre:
            sesiones[os.path.basename(sdir)]['fab'] = True
        if filtro and filtro not in nombre:
            continue
        etiquetas = {a['agentId']: a.get('label') or '?' for a in w.get('workflowProgress', [])
                     if a.get('type') == 'workflow_agent' and a.get('agentId')}
        propios = []
        for f in glob.glob(os.path.join(sdir, 'subagents', 'workflows', w.get('runId', ''), 'agent-*.jsonl')):
            rs = list(respuestas(f, set(), desde, hasta))
            if not rs:
                continue
            etiqueta = etiquetas.get(os.path.basename(f)[len('agent-'):-len('.jsonl')], '?')
            propios.append({'rol': etiqueta.split(':')[0], 'modelo': rs[-1]['modelo'], 'total': sum(r['total'] for r in rs),
                            'out': sum(r['v'][1] for r in rs), 'req': len(rs),
                            'ctx': [r['v'][0] + r['v'][2] + r['v'][3] + r['v'][1] for r in rs]})
        agentes += propios
        runs.append({'nombre': nombre, 'agentes': len(propios), 'total': sum(a['total'] for a in propios),
                     'registro': w.get('totalTokens') or 0, 'estado': w.get('status')})

    # El proyecto es el cwd de cada request, no el de arranque: una sesión abierta en ~ que
    # trabaja en tres repos reparte su gasto entre ellos.
    for r in filas:
        r['repo'] = repo_de(r['cwd'] or sesiones[r['sid']]['cwd'], home)
        r['fab'] = sesiones[r['sid']]['fab']
    destino = plegar({r['repo'] for r in filas})
    for r in filas:
        r['repo'] = destino[r['repo']]
    return filas, runs, agentes


M = lambda x: f"{x / 1e6:,.1f} M"


def tabla(titulo, cab, filas):
    print(f"\n== {titulo}")
    anchos = [max(len(str(c)), *(len(str(f[i])) for f in filas)) if filas else len(str(c)) for i, c in enumerate(cab)]
    print('  '.join(str(c).ljust(a) for c, a in zip(cab, anchos)))
    for f in filas:
        print('  '.join(str(x).ljust(a) for x, a in zip(f, anchos)))


def agrupa(filas, clave):
    g = collections.defaultdict(lambda: [0, 0, 0, 0, 0])
    for r in filas:
        a = g[clave(r)]
        for i in range(4):
            a[i] += r['v'][i]
        a[4] += 1
    return g


def por_respuestas(filas, clave, titulo, orden=None):
    g = agrupa(filas, clave)
    total = sum(sum(a[:4]) for a in g.values()) or 1
    claves = sorted(g, key=orden) if orden else sorted(g, key=lambda k: -sum(g[k][:4]))
    tabla(titulo, ['', 'total', '%', 'output', 'cache write', 'cache read', 'requests'],
          [[k, M(sum(g[k][:4])), f"{sum(g[k][:4]) / total:.0%}", M(g[k][1]), M(g[k][2]), M(g[k][3]), g[k][4]] for k in claves])


def por_agentes(agentes, clave, titulo):
    g = collections.defaultdict(list)
    for a in agentes:
        g[clave(a)].append(a)
    filas = []
    for k, L in sorted(g.items(), key=lambda x: -sum(a['total'] for a in x[1])):
        ts = sorted(a['total'] for a in L)
        filas.append([k, len(L), M(st.mean(ts)), M(st.median(ts)), M(ts[int(0.9 * (len(ts) - 1))]),
                      f"{st.mean(a['out'] for a in L) / 1e3:.0f} k", f"{st.mean(a['req'] for a in L):.0f}", M(sum(ts))])
    tabla(titulo, ['', 'agentes', 'media', 'mediana', 'p90', 'output medio', 'requests medio', 'suma'], filas)


def main():
    hoy = dt.date.today()
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--desde', default=(hoy - dt.timedelta(days=hoy.weekday())).isoformat(),
                    help='día local de inicio, AAAA-MM-DD (por defecto, el lunes de esta semana)')
    ap.add_argument('--hasta', help='día local de fin, excluido (por defecto, sin límite)')
    ap.add_argument('--por', action='append', choices=['dia', 'proyecto', 'modelo', 'fabrica', 'sesiones', 'rol',
                                                       'rol-modelo', 'runs', 'contexto'])
    ap.add_argument('--workflow', default='fabrica', help="solo Workflows cuyo nombre contenga esto ('' = todos)")
    args = ap.parse_args()
    por = args.por or ['dia', 'proyecto', 'modelo', 'fabrica']
    tz = dt.datetime.now().astimezone().tzinfo
    desde = dt.datetime.fromisoformat(args.desde).replace(tzinfo=tz)
    hasta = dt.datetime.fromisoformat(args.hasta).replace(tzinfo=tz) if args.hasta else None
    base = os.environ.get('CLAUDE_PROJECTS_DIR') or os.path.expanduser('~/.claude/projects')
    if not os.path.isdir(base):
        print(f"tokens-uso: no existe {base}", file=sys.stderr)
        return 1

    filas, runs, agentes = cargar(base, desde, hasta, args.workflow)
    total = sum(r['total'] for r in filas)
    print(f"{desde.date()} → {hasta.date() if hasta else 'ahora'}: {M(total)} en {len(filas)} requests "
          f"(output {M(sum(r['v'][1] for r in filas))}, cache read {M(sum(r['v'][3] for r in filas))})")

    for eje in por:
        if eje == 'dia':
            por_respuestas(filas, lambda r: r['ts'].strftime('%a %Y-%m-%d'), 'por día', orden=lambda k: k[4:])
        elif eje == 'proyecto':
            por_respuestas(filas, lambda r: r['repo'], 'por proyecto')
        elif eje == 'modelo':
            por_respuestas(filas, lambda r: r['modelo'], 'por modelo')
        elif eje == 'fabrica':
            por_respuestas(filas, lambda r: 'con fábrica' if r['fab'] else 'sin fábrica', 'sesiones con y sin fábrica')
        elif eje == 'sesiones':
            g = collections.defaultdict(lambda: {'t': 0, 'out': 0, 'sub': 0, 'repo': '', 'fab': False})
            for r in filas:
                s = g[r['sid']]
                s['t'] += r['total']; s['out'] += r['v'][1]; s['sub'] += r['total'] if r['sub'] else 0
                s['repo'] = r['repo']; s['fab'] = r['fab']
            top = sorted(g.items(), key=lambda x: -x[1]['t'])[:15]
            tabla('sesiones más caras', ['sesión', 'total', 'output', '% subagentes', 'fábrica', 'proyecto'],
                  [[(k or '?')[:8], M(s['t']), M(s['out']), f"{s['sub'] / max(s['t'], 1):.0%}", 'sí' if s['fab'] else 'no', s['repo']]
                   for k, s in top])
        elif eje == 'rol':
            por_agentes(agentes, lambda a: a['rol'], 'agentes de Workflow por rol')
        elif eje == 'rol-modelo':
            por_agentes(agentes, lambda a: f"{a['rol']} / {a['modelo']}", 'agentes de Workflow por rol y modelo')
        elif eje == 'runs':
            g = collections.defaultdict(list)
            for r in runs:
                g[r['nombre']].append(r)
            tabla('ejecuciones de Workflow', ['workflow', 'ejecuciones', 'agentes/ejecución', 'tokens/ejecución',
                                              'totalTokens del registro', 'estados'],
                  [[k, len(L), f"{st.mean(r['agentes'] for r in L):.1f}", M(st.mean(r['total'] for r in L)),
                    M(st.mean(r['registro'] for r in L)), dict(collections.Counter(r['estado'] for r in L))]
                   for k, L in sorted(g.items())])
        elif eje == 'contexto':
            if not agentes:
                print('\n== contexto: sin agentes de Workflow en el periodo')
                continue
            primero = [a['ctx'][0] for a in agentes]
            ultimo = sorted(a['ctx'][-1] for a in agentes)
            fijo = sum(a['ctx'][0] * len(a['ctx']) for a in agentes)
            todo = sum(sum(a['ctx']) for a in agentes) or 1
            print(f"\n== contexto de los agentes de Workflow ({len(agentes)})")
            print(f"1.ª llamada: mediana {st.median(primero) / 1e3:.0f} k · última: mediana {st.median(ultimo) / 1e3:.0f} k, "
                  f"p90 {ultimo[int(0.9 * (len(ultimo) - 1))] / 1e3:.0f} k, máx {ultimo[-1] / 1e3:.0f} k")
            print(f"prefijo fijo × llamadas = {fijo / todo:.0%} del gasto; contexto que crece = {1 - fijo / todo:.0%}")
    return 0


if __name__ == '__main__':
    sys.exit(main())
