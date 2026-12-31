#!/usr/bin/env bash
# Regla dura P7: la telemetría o el logging de un hook nunca rompe lo que
# instrumenta. Ejecuta CADA hook declarado en hooks.json (scripts del plugin y
# `exo hook claude <evento>`) con un payload mínimo en tres modos:
#   base — state dir y log escribibles (referencia),
#   ro   — EXO_STATE_DIR y REFLEX_LOG_FILE en un dir sin escritura (chmod 555),
#   nx   — log y state dir en una ruta inexistente que no se puede crear.
# Aserción: en ro y nx el hook sale con 0 y su veredicto (bloquea o no) es el
# mismo que en base. Un bloqueo que solo aparece sin escritura es atribuible al
# logging. Y en base el hook tiene que escribir estado: si no, su verde en ro y
# nx no ejercita ningún logging (#331).
#
# Antes del hooks.json real corren dos canarios que tienen que salir en rojo; si
# no, el instrumento no distingue y el verde no vale: un hook que escribe el log
# sin `|| true` bajo `set -e`, y uno que no escribe nada.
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
# Sesión distinta por ejecución y por modo: hay hooks que avisan una vez por
# sesión con un centinela fuera del state dir. Con una sesión fija, la segunda
# ejecución no loguea nada y ro/nx callan por el centinela que dejó base.
SID="ro-${T##*[./]}"
# clean-orchestrator-research.sh fija su centinela en /tmp, sin override.
trap 'chmod -R u+w "$T" 2>/dev/null; rm -rf "$T" "/tmp/claude-clean-orch-$SID-"{base,ro,nx}' EXIT
mkdir -p "$T/bin" "$T/w" "$T/ro" "$T/base/state"
ln -s "$BIN" "$T/bin/exo"
chmod 555 "$T/ro"
# root ignora los permisos: sin esto, ro sería un modo escribible y el verde, falso.
if ( : > "$T/ro/sonda" ) 2>/dev/null; then
  echo "test-hooks-ro: $T/ro es escribible pese a chmod 555 (¿root?): el test no mediría nada" >&2
  exit 1
fi
: > "$T/transcript.jsonl"

# Material de los payloads propios (payload_propio).
for _ in {1..60}; do echo '{}'; done > "$T/largo.jsonl"
cat > "$T/visto-bueno.jsonl" <<'EOF'
{"type":"user","uuid":"h1","timestamp":"2026-10-10T10:00:00Z","message":{"role":"user","content":"haz la cosa"}}
{"type":"assistant","uuid":"a1","timestamp":"2026-10-10T10:01:00Z","message":{"role":"assistant","content":[{"type":"text","text":"Mi recomendación: aplicar el cambio en el módulo. ¿Te parece?"}]}}
EOF
cat > "$T/subagente.jsonl" <<'EOF'
{"type":"user","message":{"role":"user","content":[{"tool_use_id":"t1","type":"tool_result","content":"Command running in background with ID: bviva0000. Output is being written to: /x/bviva0000.output. You will be notified when it completes.","is_error":false}]}}
EOF
mkdir -p "$T/sdd/.superpowers/sdd/ola"
: > "$T/sdd/.superpowers/sdd/ola/progress.md"

PASS=0; FAIL=0
ok()  { echo "PASS: $1"; PASS=$((PASS+1)); }
bad() { echo "FAIL: $1"; FAIL=$((FAIL+1)); }

# Lo que un hook necesita, encima del payload mínimo, para llegar a su rama de
# logging. Los que no salen aquí llegan con el mínimo.
payload_propio() { # $1 comando
  case "$1" in
    # Entrega de un executor sin testigo RED.
    */red-gate.sh*) jq -cn '{agent_id:"a1", agent_type:"exo:executor", tool_input:{message:"hecho"}}' ;;
    # Ledger SDD fresco, una tarea de fondo viva y ningún cron.
    */sdd-wake-guard.sh*) jq -cn --arg cwd "$T/sdd" '{cwd:$cwd, session_crons:[], background_tasks:[{id:"b1", type:"shell", status:"running"}]}' ;;
    # Transcript por encima del umbral: loguea el testigo y el recordatorio.
    */document-remind.sh*) jq -cn --arg tr "$T/largo.jsonl" '{transcript_path:$tr}' ;;
    # Cierre que pide visto bueno sin haber delegado.
    */delegar-decision.sh*) jq -cn --arg tr "$T/visto-bueno.jsonl" '{transcript_path:$tr}' ;;
    # Subagente con una tarea de fondo propia viva.
    */subagent-bg-guard.sh*) jq -cn --arg tr "$T/subagente.jsonl" '{agent_id:"a1", agent_transcript_path:$tr, background_tasks:[{id:"bviva0000", status:"running"}]}' ;;
    *) echo '{}' ;;
  esac
}

# Payload mínimo válido para el evento y la primera herramienta del matcher, más
# lo propio del hook.
payload() { # $1 evento, $2 tool ("" sin tool), $3 modo, $4 comando
  jq -cn --arg ev "$1" --arg tool "$2" --arg cwd "$T/w" --arg tr "$T/transcript.jsonl" \
    --arg sid "$SID-$3" --argjson propio "$(payload_propio "$4")" '
    {session_id:$sid, cwd:$cwd, hook_event_name:$ev, transcript_path:$tr,
     agent_id:"", agent_type:"", source:"startup", prompt:"hola", stop_hook_active:false}
    + (if $tool == "" then {} else
        {tool_name:$tool,
         tool_input:({Bash:{command:"git stash"}, PowerShell:{command:"git stash"},
                      Edit:{file_path:($cwd+"/a.txt"), old_string:"a", new_string:"b"},
                      Write:{file_path:($cwd+"/a.txt"), content:"a"},
                      Read:{file_path:($cwd+"/a.txt")},
                      WebSearch:{query:"x"}}[$tool] // {}),
         tool_response:{}} end)
    + $propio'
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
  # Here-strings, no tuberías: un hook que no lee stdin (o un grep -q que corta
  # al primer acierto) mata a printf con SIGPIPE y pipefail lo cuenta como fallo.
  out="$(env -i PATH="$T/bin:$PATH" HOME="$T/home-$3" \
    CLAUDE_PLUGIN_ROOT="$ROOT" EXO_STATE_DIR="$estado" REFLEX_LOG_FILE="$log" \
    REMIND_SENTINEL_DIR="$T/home-$3" \
    timeout 30 bash -c "$1" <<<"$2" 2>"$T/err")"
  rc=$?
  bloquea=no
  if [ "$rc" -eq 2 ] || grep -Eq '"decision"[[:space:]]*:[[:space:]]*"block"|"permissionDecision"[[:space:]]*:[[:space:]]*"deny"' <<<"$out"; then
    bloquea=si
  fi
}

bytes_estado() { find "$T/base/state" -type f -exec cat {} + 2>/dev/null | wc -c; }

# Recorre un hooks.json; devuelve el número de hooks que fallan P7.
revisa() { # $1 hooks.json
  local n=0 ev matcher cmd tool rc0 b0 antes id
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
    mkdir -p "$T/home-base" "$T/home-ro" "$T/home-nx"
    antes="$(bytes_estado)"
    corre "$cmd" "$(payload "$ev" "$tool" base "$cmd")" base; rc0=$rc; b0=$bloquea
    if [ "$(bytes_estado)" = "$antes" ]; then
      bad "$ev/${tool:-*}: no escribió estado en base, así que ro/nx no ejercitan su logging: $cmd (dale en payload_propio un payload que alcance su rama de logging; si no tiene ninguna, exceptúalo aquí con su motivo)"
      n=$((n+1))
    elif [ "$(payload_propio "$cmd")" != "{}" ]; then
      # Un hook con payload propio loguea con su nombre: crecer no basta, porque
      # document-remind.sh también escribe por otra rama (el testigo de reglas).
      id="$(basename "$cmd" .sh)"
      if ! grep -q "\"reflex\":\"$id\"" "$T/base/state/reflex-log.jsonl"; then
        bad "$ev/${tool:-*}: escribió estado en base pero no la línea «$id» del reflex-log: su payload_propio ya no alcanza esa rama: $cmd"
        n=$((n+1))
      fi
    fi
    for modo in ro nx; do
      corre "$cmd" "$(payload "$ev" "$tool" "$modo" "$cmd")" "$modo"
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

# Canarios: con cada comando, revisa tiene que dar exactamente esos fallos.
canario() { # $1 comando, $2 fallos esperados, $3 qué caza
  local pass0=$PASS fail0=$FAIL n
  jq -n --arg c "$1" '{hooks:{Stop:[{hooks:[{type:"command", command:$c}]}]}}' > "$T/canario.json"
  revisa "$T/canario.json" >/dev/null; n=$?
  PASS=$pass0; FAIL=$fail0
  if [ "$n" -ne "$2" ]; then
    echo "FAIL: canario — $3: $n fallos, esperaba $2; el instrumento no distingue"
    exit 1
  fi
  ok "canario en rojo: el instrumento caza $3"
}
# shellcheck disable=SC2016 # la expande el bash del hook
canario 'set -e; echo x >> "$REFLEX_LOG_FILE"' 2 "un hook que rompe sin escritura"
canario 'true' 1 "un hook que no escribe estado"

revisa "$HOOKS"
echo "test-hooks-ro: $PASS pass, $FAIL fail"
[ "$FAIL" -eq 0 ]
