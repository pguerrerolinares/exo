#!/usr/bin/env bash
# scripts/kb-uso.py sobre un state dir sintético: un caso por clasificación,
# más una línea corrupta en el log y en un journal (escritura concurrente).
set -uo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel) || exit 1
[ -n "$repo" ] || { echo "test-kb-uso: sin raíz del repo" >&2; exit 1; }
command -v jq >/dev/null 2>&1 || { echo "test-kb-uso: jq requerido" >&2; exit 1; }
py=python3; command -v python3 >/dev/null 2>&1 || py=python
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/state/sessions" "$t/proy/p1"

ev() { # sid reflex payload ts
  printf '{"reflex":"%s","session_id":"%s","payload":"%s","ts":"%s","agent_id":""}\n' "$2" "$1" "$3" "$4"
}
jr() { # sid ts tool cmd
  printf '{"ts":"%s","kind":"tool","tool":"%s","clase":"x","cmd":"%s","paths":[],"ok":true,"agent_id":""}\n' "$2" "$3" "$4" >> "$t/state/sessions/claude-$1.jsonl"
}
log="$t/state/reflex-log.jsonl"
{
  # A: mapa solo, consulta antes con aviso de search-first-ok
  ev A kb-piezas "mapa=1 compromiso=0 bloqueo=0" 2026-12-01T10:00:00Z
  ev A search-first-ok "via=bash" 2026-12-01T10:01:00Z
  # B: mapa+bloqueo, deny y búsqueda después
  ev B kb-piezas "mapa=1 compromiso=0 bloqueo=1" 2026-12-02T10:00:00Z
  ev B search-first-deny "" 2026-12-02T10:01:00Z
  echo 'linea corrupta {"reflex":"search-fi'
  # C: línea base, aviso y nunca busca
  ev C search-first "" 2026-12-02T11:00:00Z
  # E: las tres piezas, dos compromisos inyectados y uno omitido
  ev E kb-piezas "mapa=1 compromiso=1 bloqueo=1" 2026-12-02T12:00:00Z
  ev E kb-compromiso "" 2026-12-02T12:00:01Z
  ev E kb-compromiso "" 2026-12-02T12:05:00Z
  ev E kb-compromiso "omitido=slash" 2026-12-02T12:06:00Z
  ev E search-first-ok "via=read" 2026-12-02T12:07:00Z
  # F: solo piezas, nunca actuó
  ev F kb-piezas "mapa=1 compromiso=0 bloqueo=0" 2026-12-02T13:00:00Z
} > "$log"
jr B 2026-12-02T10:02:00Z PowerShell 'exo search \"x\"'
echo 'basura {' >> "$t/state/sessions/claude-B.jsonl"
jr C 2026-12-02T11:01:00Z Edit ""
# D: sin eventos, búsqueda antes del primer Edit (línea base)
jr D 2026-11-10T09:00:00Z Bash 'exo search \"y\"'
jr D 2026-11-10T09:01:00Z Edit ""
# G: sin eventos, Edit sin búsqueda previa
jr G 2026-11-10T09:00:00Z Edit ""

echo '{"entrypoint":"claude-desktop"}' > "$t/proy/p1/A.jsonl"
echo '{"entrypoint":"cli"}' > "$t/proy/p1/B.jsonl"
echo '{"entrypoint":"cli"}' > "$t/proy/p1/E.jsonl"
echo '{"entrypoint":"cli"}' > "$t/proy/p1/D.jsonl"

run() { EXO_STATE_DIR="$t/state" CLAUDE_PROJECTS_DIR="$t/proy" "$py" "$repo/scripts/kb-uso.py" "$@"; }
fallos=0
chk() { # descripción esperado real
  if [ "$2" = "$3" ]; then echo "[OK] $1"; else echo "[FAIL] $1: esperaba '$2', obtuve '$3'" >&2; fallos=1; fi
}
j=$(run --json | tr -d '\r') || { echo "[FAIL] kb-uso.py --json salió con error" >&2; exit 1; }
q() { printf '%s' "$j" | jq -r "$1" | tr -d '\r'; }
fila() { q ".filas[] | select(.entrypoint==\"$1\" and .piezas==\"$2\") | $3"; }

chk "total: F no actuó y no cuenta" 6 "$(q .total.sesiones)"
chk "A antes (ok)" 1 "$(fila claude-desktop mapa .antes)"
chk "B deny + despues" "1 1" "$(fila cli mapa+bloqueo '"\(.deny) \(.despues)"')"
# C (aviso, sin búsqueda) y G (sin eventos ni búsqueda) caen en la misma fila: ambas nunca
chk "C aviso, C y G nunca" "1 2" "$(fila desconocido pre '"\(.aviso) \(.nunca)"')"
chk "D antes por journal sin eventos" 1 "$(fila cli pre .antes)"
chk "E compromisos inyectados (sin omitidos)" 2 "$(fila cli mapa+compromiso+bloqueo .compromisos)"
chk "antes sin deny: A, D, E" 3 "$(q .total.antes_sin_deny)"
chk "pct 3/6" 50 "$(q .total.pct_antes_sin_deny | sed 's/\.0$//')"
chk "--desde recorta D y G" 4 "$(run --json --desde 2026-12-01 | jq -r .total.sesiones | tr -d '\r')"
tabla=$(run)
if printf '%s' "$tabla" | grep -q '^TOTAL' && printf '%s' "$tabla" | grep -q 'objetivo'; then
  echo "[OK] tabla con TOTAL y criterio"
else
  echo "[FAIL] tabla sin TOTAL/criterio" >&2; fallos=1
fi
exit "$fallos"
