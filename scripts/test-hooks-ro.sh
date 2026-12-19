#!/usr/bin/env bash
# Regla dura P7: la telemetría o el logging de un hook nunca rompe lo que
# instrumenta. Ejecuta CADA hook declarado en hooks.json (scripts del plugin y
# `exo hook claude <evento>`) con un payload mínimo en tres modos:
#   base — state dir y log escribibles (referencia),
#   ro   — EXO_STATE_DIR y REFLEX_LOG_FILE en un dir sin escritura (chmod 555),
#   nx   — log y state dir en una ruta inexistente que no se puede crear.
# Aserción: en ro y nx el hook sale con 0 y su veredicto (bloquea o no) es el
# mismo que en base. Un bloqueo que solo aparece sin escritura es atribuible al
# logging.
#
# Antes del hooks.json real corre un canario: un hook que escribe el log sin
# `|| true` bajo `set -e` tiene que salir en rojo; si no, el instrumento no
# distingue y el verde no vale.
#
# Uso: test-hooks-ro.sh [<hooks.json>]   (default plugins/exo/hooks/hooks.json)
# EXO_BIN apunta a un binario ya compilado; sin él compila el debug del engine.
set -uo pipefail
RAIZ="$(git rev-parse --show-toplevel)" || exit 1
cd "$RAIZ" || exit 1
HOOKS="${1:-plugins/exo/hooks/hooks.json}"
[ -f "$HOOKS" ] || { echo "test-hooks-ro: no existe $HOOKS" >&2; exit 1; }
HOOKS="$(cd "$(dirname "$HOOKS")" && pwd)/$(basename "$HOOKS")"
ROOT="$(dirname "$(dirname "$HOOKS")")"   # CLAUDE_PLUGIN_ROOT del hooks.json

BIN="${EXO_BIN:-}"
if [ -z "$BIN" ]; then
  cargo build --quiet --locked --manifest-path engine/Cargo.toml || {
    echo "test-hooks-ro: no compila el engine" >&2; exit 1; }
  BIN="$RAIZ/engine/target/debug/exo"
fi
[ -x "$BIN" ] || { echo "test-hooks-ro: falta $BIN" >&2; exit 1; }

T="$(mktemp -d)"
trap 'chmod -R u+w "$T" 2>/dev/null; rm -rf "$T"' EXIT
mkdir -p "$T/bin" "$T/w" "$T/ro" "$T/base/state"
ln -s "$BIN" "$T/bin/exo"
chmod 555 "$T/ro"
# root ignora los permisos: sin esto, ro sería un modo escribible y el verde, falso.
if ( : > "$T/ro/sonda" ) 2>/dev/null; then
  echo "test-hooks-ro: $T/ro es escribible pese a chmod 555 (¿root?): el test no mediría nada" >&2
  exit 1
fi
: > "$T/transcript.jsonl"

PASS=0; FAIL=0
ok()  { echo "PASS: $1"; PASS=$((PASS+1)); }
bad() { echo "FAIL: $1"; FAIL=$((FAIL+1)); }

# Payload mínimo válido para el evento y la primera herramienta del matcher.
payload() { # $1 evento, $2 tool ("" sin tool)
  jq -cn --arg ev "$1" --arg tool "$2" --arg cwd "$T/w" --arg tr "$T/transcript.jsonl" '
    {session_id:"ro-test", cwd:$cwd, hook_event_name:$ev, transcript_path:$tr,
     agent_id:"", agent_type:"", source:"startup", prompt:"hola", stop_hook_active:false}
    + (if $tool == "" then {} else
        {tool_name:$tool,
         tool_input:({Bash:{command:"git stash"}, PowerShell:{command:"git stash"},
                      Edit:{file_path:($cwd+"/a.txt"), old_string:"a", new_string:"b"},
                      Write:{file_path:($cwd+"/a.txt"), content:"a"},
                      Read:{file_path:($cwd+"/a.txt")},
                      WebSearch:{query:"x"}}[$tool] // {}),
         tool_response:{}} end)'
}

# Corre un hook en un modo; deja rc y bloquea (si|no).
corre() { # $1 comando, $2 payload, $3 modo
  local estado log
  case "$3" in
    base) estado="$T/base/state"; log="$T/base/state/reflex-log.jsonl" ;;
    ro)   estado="$T/ro";         log="$T/ro/reflex-log.jsonl" ;;
    nx)   estado="$T/ro/no/state"; log="$T/ro/no/existe/reflex-log.jsonl" ;;
  esac
  local out
  out="$(printf '%s' "$2" | env -i PATH="$T/bin:$PATH" HOME="$T/home-$3" \
    CLAUDE_PLUGIN_ROOT="$ROOT" EXO_STATE_DIR="$estado" REFLEX_LOG_FILE="$log" \
    timeout 30 bash -c "$1" 2>"$T/err")"
  rc=$?
  bloquea=no
  if [ "$rc" -eq 2 ] || printf '%s' "$out" | grep -Eq '"decision"[[:space:]]*:[[:space:]]*"block"|"permissionDecision"[[:space:]]*:[[:space:]]*"deny"'; then
    bloquea=si
  fi
}

bytes_estado() { find "$T/base/state" -type f -exec cat {} + 2>/dev/null | wc -c; }

# Recorre un hooks.json; devuelve el número de hooks que fallan P7.
revisa() { # $1 hooks.json
  local n=0 ev matcher cmd tool pl rc0 b0 antes
  # Separador \x1f: con tabulador, `read` colapsa el campo matcher vacío.
  while IFS=$'\x1f' read -r ev matcher cmd; do
    tool=""
    case "$matcher" in
      ""|null|"*") ;;
      *) tool="$(printf '%s' "$matcher" | sed -E 's/^\^?\(?//; s/[|)$].*//')" ;;
    esac
    # Sin el `|| exit 0` del hooks.json: mide el código de salida del propio
    # `exo hook`, que esa red taparía.
    cmd="${cmd% || exit 0}"
    pl="$(payload "$ev" "$tool")"
    mkdir -p "$T/home-base" "$T/home-ro" "$T/home-nx"
    antes="$(bytes_estado)"
    corre "$cmd" "$pl" base; rc0=$rc; b0=$bloquea
    # Con este payload el hook no escribe estado: su verde en ro/nx no ejercita el logging.
    [ "$(bytes_estado)" != "$antes" ] || echo "NOTA: $ev/${tool:-*}: no escribió estado en base; ro/nx no ejercitan su logging: $cmd"
    for modo in ro nx; do
      corre "$cmd" "$pl" "$modo"
      if [ "$rc" -eq 0 ] && [ "$bloquea" = "$b0" ]; then
        ok "$ev/${tool:-*} [$modo]: $cmd"
      else
        bad "$ev/${tool:-*} [$modo]: $cmd (rc=$rc base_rc=$rc0 bloquea=$bloquea base=$b0 stderr=$(head -c 300 "$T/err"))"
        n=$((n+1))
      fi
    done
  done < <(jq -r '.hooks | to_entries[] | .key as $k | .value[] | (.matcher // "") as $m | .hooks[] | select(.type == "command") | [$k, $m, .command] | join("\u001f")' "$1" | tr -d '\r')
  return "$n"
}

# Canario: el instrumento tiene que cazar un hook que rompe al no poder loguear.
CANARIO="$T/canario/hooks/hooks.json"
mkdir -p "$(dirname "$CANARIO")"
cat > "$CANARIO" <<'EOF'
{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"set -e; echo x >> \"$REFLEX_LOG_FILE\""}]}]}}
EOF
ROOT_REAL="$ROOT"; ROOT="$T/canario"
PASS0=$PASS; FAIL0=$FAIL
if revisa "$CANARIO" >/dev/null; then
  echo "FAIL: canario — un hook que rompe sin escritura pasó: el instrumento no distingue"
  exit 1
fi
PASS=$PASS0; FAIL=$FAIL0
ok "canario en rojo: el instrumento caza un hook que rompe sin escritura"
ROOT="$ROOT_REAL"

revisa "$HOOKS"
echo "test-hooks-ro: $PASS pass, $FAIL fail"
[ "$FAIL" -eq 0 ]
