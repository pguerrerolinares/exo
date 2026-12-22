#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# Librería común de los guiones de memauto-v1. Se carga con `. comun.sh`.
# Cada guion prepara su propio entorno temporal siguiendo la receta del plan,
# manda los payloads reales del harness por stdin al binario del worktree y
# sale con 0 solo si se cumple el `se_cumple_si` de su escenario.
set -uo pipefail

W="${EXO_W:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)}"
BIN_DIR="$W/engine/target/debug"
[ -x "$BIN_DIR/exo" ] || { echo "FALTA el binario: cargo build --manifest-path $W/engine/Cargo.toml" >&2; exit 2; }

FALLOS=0
ok()   { echo "  ok   · $*"; }
mal()  { echo "  FALLA · $*"; FALLOS=$((FALLOS+1)); }
nota() { echo "  ---  · $*"; }
# comprueba "descripcion" comando...   (pasa si el comando sale 0)
comprueba() { local d="$1"; shift; if "$@"; then ok "$d"; else mal "$d"; fi; }
fin() {
  if [ "$FALLOS" -eq 0 ]; then echo "RESULTADO $(basename "$0"): PASA"; exit 0
  else echo "RESULTADO $(basename "$0"): FALLA ($FALLOS comprobaciones)"; exit 1; fi
}

# Entorno de la receta. Deja exportados T, HOME, EXO_STATE_DIR, EXO_CONFIG, PATH.
# $1 = valor de EXO_CAPTURA_OCIOSA_S (vacío = no se exporta).
entorno_base() {
  HOME_REAL="${HOME_REAL:-$HOME}"
  T="$(mktemp -d "${TMPDIR:-/tmp}/memauto-XXXXXX")"
  export T
  export HOME="$T/home" EXO_STATE_DIR="$T/state" EXO_CONFIG="$T/home/.exo/config.toml"
  unset EXO_KB EXO_INDEX EXO_DB EXO_BIN EXO_CAPTURA EXO_CAPTURA_OCIOSA_S
  export PATH="$BIN_DIR:$PATH"
  export HF_HOME="${HF_HOME_REAL:-$HOME_REAL/.cache/huggingface}"
  mkdir -p "$HOME"
  git config --global user.email ana@example.com
  git config --global user.name Ana
  [ "${GUION_CONSERVA:-0}" = 1 ] || trap 'rm -rf "$T"' EXIT
  echo "T=$T"
}
entorno() {
  entorno_base
  exo init --kb "$T/kb" --name kbprueba >"$T/init.log" 2>&1 || { cat "$T/init.log"; echo "exo init falló" >&2; exit 2; }
  # Fechado en el pasado: hecho en el mismo segundo que la sesión, contaría como trabajo suyo (#336).
  git init -q "$T/repo" && GIT_AUTHOR_DATE=2020-01-01T00:00:00Z GIT_COMMITTER_DATE=2020-01-01T00:00:00Z \
    git -C "$T/repo" commit -q --allow-empty -m inicio
  # La KB tiene que estar bajo $T: nunca la real.
  local CFG; CFG="$(exo config 2>&1)"; grep -q "kb.path *$T/kb" <<<"$CFG" || { echo "$CFG"; echo "la config no apunta a \$T/kb" >&2; exit 2; }
  [ -n "${1:-}" ] && export EXO_CAPTURA_OCIOSA_S="$1"
  return 0
}

sid8() { printf '%s' "$1" | cut -c1-8; }
BANDEJA() { echo "$T/kb/log/sesiones-ana.md"; }

# Envío de eventos. Cada uno deja RC (exit code) y OUT (stdout) y los apunta en $T/hooks.tsv.
RC=0; OUT=""; HOOKS_MAL=0
_envia() { # harness evento json [args extra...]
  local h="$1" e="$2" j="$3"; shift 3
  OUT="$(printf '%s' "$j" | exo hook "$h" "$e" "$@" 2>>"$T/hooks.err")"; RC=$?
  printf '%s\t%s\t%s\n' "$e" "$RC" "${#OUT}" >>"$T/hooks.tsv"
  [ "$RC" -eq 0 ] || { HOOKS_MAL=$((HOOKS_MAL+1)); echo "  !!  exo hook $h $e salió con $RC"; }
  return 0
}
CWD_DE() { echo "${GUION_CWD:-$T/repo}"; }
ev_start() { # sid
  _envia claude SessionStart "$(jq -cn --arg s "$1" --arg t "$T/t.jsonl" --arg c "$(CWD_DE)" \
    '{session_id:$s,transcript_path:$t,cwd:$c,hook_event_name:"SessionStart",source:"startup"}')" --min 0.18.0
}
ev_edit() { # sid ruta_absoluta
  _envia claude PostToolUse "$(jq -cn --arg s "$1" --arg c "$(CWD_DE)" --arg f "$2" \
    '{session_id:$s,cwd:$c,hook_event_name:"PostToolUse",tool_name:"Edit",tool_input:{file_path:$f,old_string:"a",new_string:"b"},tool_response:{}}')"
}
ev_read() { # sid ruta
  _envia claude PostToolUse "$(jq -cn --arg s "$1" --arg c "$(CWD_DE)" --arg f "$2" \
    '{session_id:$s,cwd:$c,hook_event_name:"PostToolUse",tool_name:"Read",tool_input:{file_path:$f},tool_response:{type:"text",file:{filePath:$f,content:"uno",numLines:1,startLine:1,totalLines:1}}}')"
}
ev_bash() { # sid comando
  _envia claude PostToolUse "$(jq -cn --arg s "$1" --arg c "$(CWD_DE)" --arg k "$2" \
    '{session_id:$s,cwd:$c,hook_event_name:"PostToolUse",tool_name:"Bash",tool_input:{command:$k},tool_response:{stdout:"",stderr:"",interrupted:false,isImage:false}}')"
}
ev_stop() { # sid mensaje
  _envia claude Stop "$(jq -cn --arg s "$1" --arg c "$(CWD_DE)" --arg m "$2" \
    '{session_id:$s,cwd:$c,hook_event_name:"Stop",stop_hook_active:false,last_assistant_message:$m,background_tasks:[]}')"
}
ev_end() { # sid
  _envia claude SessionEnd "$(jq -cn --arg s "$1" --arg c "$(CWD_DE)" \
    '{session_id:$s,cwd:$c,hook_event_name:"SessionEnd",reason:"prompt_input_exit"}')"
}

# --- Reloj. En esta máquina (WSL2) el reloj de pared da saltos atrás de ~2,4 s cada poco
# (dmesg: "Time jumped backwards"). El producto mide la ociosidad con el reloj de pared, así que
# un `sleep 2` puede no ser "2 s" para él. Las esperas de ociosidad del escenario se hacen
# contra el reloj de pared y los cronómetros contra el monotónico.
ahora_us() { local t=$EPOCHREALTIME; echo "${t/[.,]/}"; }           # pared, microsegundos
mono_ms()  { # monotónico, ms (perl si está; si no, /proc/uptime con resolución de 10 ms)
  perl -MTime::HiRes=clock_gettime,CLOCK_MONOTONIC -e 'printf "%d\n", clock_gettime(CLOCK_MONOTONIC)*1000' 2>/dev/null \
    || awk '{printf "%d\n", $1*1000}' /proc/uptime
}
# espera_pared SEG: duerme SEG s y, si el reloj de pared retrocedió, sigue hasta que también él
# haya avanzado SEG s. Con un reloj sano equivale a `sleep SEG`.
espera_pared() {
  local obj=$(( $(ahora_us) + $(awk -v s="$1" 'BEGIN{printf "%d", s*1000000}') ))
  sleep "$1"
  while [ "$(ahora_us)" -lt "$obj" ]; do sleep 0.1; done
}
# Recorrido no válido por culpa del entorno (no del producto): sale con 75 y el guion se repite.
invalido() { echo "RECORRIDO NO VÁLIDO: $*" >&2; exit 75; }
# reintenta_si_invalido "$0" "$@": al principio del guion; repite hasta 5 veces si sale con 75.
reintenta_si_invalido() {
  [ -n "${GUION_INTENTO:-}" ] && return 0
  local n rc
  for n in 1 2 3 4 5; do
    GUION_INTENTO=$n bash "$@"; rc=$?
    [ "$rc" -eq 75 ] || exit "$rc"
    echo "  ---  · intento $n no válido; se repite con un entorno nuevo"
  done
  echo "RESULTADO $(basename "$1"): NO CONCLUYENTE (5 recorridos no válidos)"; exit 75
}

# espera_hasta SEGUNDOS comando...  → 0 en cuanto el comando sale 0; 1 si se agota.
espera_hasta() {
  local lim="$1"; shift
  local fin=$(( $(date +%s) + lim ))
  while :; do
    if "$@" >/dev/null 2>&1; then return 0; fi
    [ "$(date +%s)" -ge "$fin" ] && return 1
    sleep 0.25
  done
}
# Cabeceras `## ` que llevan el sid8, en un fichero (0 si no existe).
cabeceras_de() { # sid [fichero]
  local f="${2:-$(BANDEJA)}"; [ -f "$f" ] || { echo 0; return; }
  grep -c "^## .*$(sid8 "$1")" "$f" || true
}
hay_cabecera() { [ "$(cabeceras_de "$@")" -ge 1 ]; }
# Asiento de la sesión en el libro (lo que alimenta `exo captura tasa`).
LIBRO() { echo "${EXO_STATE_DIR}/memoria-log.jsonl"; }
asientos_de() { [ -f "$(LIBRO)" ] && jq -c --arg s "$1" 'select(.session_id==$s)' "$(LIBRO)" 2>/dev/null; }
hay_asiento() { [ -n "$(asientos_de "$1")" ]; }
ultimo_asiento() { asientos_de "$1" | tail -1; }
sin_pendientes() { [ -z "$(ls -A "$EXO_STATE_DIR/captura/pendientes" "$EXO_STATE_DIR/captura/en-curso" 2>/dev/null | grep -v ':$' | grep .)" ]; }
# Espera a que la sesión quede asentada (lo que `exo captura tasa` enseña) y sin borradores en vuelo.
# Para las comprobaciones negativas: si no se asienta, se agotan los segundos del escenario.
espera_asentada() { # segundos sid...
  local lim="$1"; shift; local s
  _todas() { for s in "$@"; do hay_asiento "$s" || return 1; done; sin_pendientes; }
  espera_hasta "$lim" _todas "$@" || nota "tras ${lim} s no hay asiento de todas las sesiones (se esperó el tiempo completo)"
}
kb_limpia() { [ -z "$(git -C "${1:-$T/kb}" status --porcelain)" ]; }
sesion_completa() { # sid mensaje [fichero]
  ev_start "$1"; ev_edit "$1" "${3:-$T/repo/src/a.txt}"; ev_stop "$1" "$2"; ev_end "$1"
}
# Entrada de una sesión: desde su cabecera (la n-ésima, por defecto la 1ª) hasta la siguiente `## ` o EOF.
entrada_de() { # sid [n] [fichero]
  local f="${3:-$(BANDEJA)}"; [ -f "$f" ] || return 0
  awk -v s="$(sid8 "$1")" -v n="${2:-1}" '
    /^## / { if (dentro) dentro=0; if (index($0,s)) { k++; if (k==n) dentro=1 } }
    dentro { print }' "$f"
}
commits_kb() { git -C "${1:-$T/kb}" log --oneline | wc -l | tr -d ' '; }
tasa() { exo captura tasa --json; }
contiene()    { grep -q -- "$2" <<<"$1"; }
no_contiene() { ! grep -q -- "$2" <<<"$1"; }
# Ninguna cabecera `## ` con el sid8 en todo kb/log/.
sin_cabecera_en_log() { ! grep -rq "^## .*$(sid8 "$1")" "${2:-$T/kb}/log/" 2>/dev/null; }
veces() { # texto fichero → nº de apariciones (no de líneas)
  [ -f "$2" ] || { echo 0; return; }; grep -o -- "$1" "$2" | wc -l | tr -d ' '
}
cabeceras_total() { [ -f "${1:-$(BANDEJA)}" ] || { echo 0; return; }; grep -c '^## ' "${1:-$(BANDEJA)}" || true; }
cabeceras_head() { git -C "${1:-$T/kb}" show HEAD:log/sesiones-ana.md 2>/dev/null | grep -c '^## ' || true; }
