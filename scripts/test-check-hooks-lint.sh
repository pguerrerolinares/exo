#!/usr/bin/env bash
# Falsabilidad de scripts/check-hooks-lint.sh: rojo contra hooks de prueba con
# `exit_code` o `cmd &` sin redirigir, verde contra los limpios y el repo real.
set -uo pipefail
RAIZ="$(git rev-parse --show-toplevel)" || exit 1
if [ -z "$RAIZ" ]; then echo "test-check-hooks-lint: sin toplevel" >&2; exit 1; fi
cd "$RAIZ" || exit 1
CHECK="$RAIZ/scripts/check-hooks-lint.sh"

T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { echo "PASS: $1"; PASS=$((PASS+1)); }
bad() { echo "FAIL: $1"; FAIL=$((FAIL+1)); }

corre() { # $1 = contenido del hook; $2 = nombre (default x.sh); deja rc y out
  local P="$T/p"; rm -rf "$P"; mkdir -p "$P"
  printf '%s\n' "$1" > "$P/${2:-x.sh}"
  out="$(bash "$CHECK" "$P" 2>&1)"; rc=$?
}
rojo()  { if [ $rc -eq 1 ] && printf '%s' "$out" | grep -q "x.sh:1: $2"; then ok "$1"; else bad "$1 (rc=$rc out=$out)"; fi; }
verde() { if [ $rc -eq 0 ]; then ok "$1"; else bad "$1 (rc=$rc out=$out)"; fi; }

# shellcheck disable=SC2016 # el contenido es texto literal del fixture
{
# P4
corre 'rc="$(jq -r ".tool_response.exit_code // 0" <<< "$IN")"'
rojo p4_jq_tool_response P4
corre 'jq -e ".exit_code != 0" <<< "$IN" && exit 2'
rojo p4_jq_suelto P4
corre '# exit_code no existe en PostToolUse: usa PostToolUseFailure'
verde p4_en_comentario_pasa
corre 'rc="$(jq -r .exit_code <<< "$IN")" # hooks-lint: permite fixture del lint'
verde p4_permitido_pasa

# P6
corre 'sleep 5 &'
rojo p6_sin_redirigir P6
corre 'exo index >/dev/null 2>&1 &'
rojo p6_sin_stdin P6
corre 'exo index </dev/null 2>/dev/null &'
rojo p6_sin_stdout P6
corre 'exo index </dev/null >/dev/null &'
rojo p6_sin_stderr P6
corre 'exo index </dev/null >/dev/null 2>&1 &'
verde p6_todo_redirigido_pasa
corre 'exo index </dev/null &>/dev/null &'
verde p6_amp_mayor_pasa
corre '( exo index ) <&- >>"$LOG" 2>>"$LOG" &'
verde p6_cierra_stdin_y_append_pasa
corre 'exo index &   # hooks-lint: permite el harness lo lanza con async'
verde p6_permitido_pasa
corre 'a && b &&'
verde p6_and_final_no_es_background
corre 'echo "a & b"'
verde p6_amp_en_medio_pasa
corre 'sleep 5 & # sin redirigir'
rojo p6_con_comentario_detras P6
corre 'sleep 5 & disown'
rojo p6_disown P6
corre '(sleep 5 &)'
rojo p6_subshell P6
corre 'sleep 5 & pid=$!'
rojo p6_pid P6
corre '{ sleep 5 & } 2>/dev/null'
rojo p6_llaves P6
corre 'exo index </dev/null >/dev/null 2>&1 & disown'
verde p6_disown_redirigido_pasa
corre 'a | b |& c; x >&2; y 2>&1 | z'
verde p6_sin_background_pasa
corre 'a && (exo i </dev/null >/dev/null 2>&1 &) && b'
verde p6_subshell_redirigido_pasa
corre 'n=$(( $? & 127 ))'
verde p6_and_bit_a_bit_pasa

# Alcance
corre 'sleep 5 &' test-x.sh
echo 'true' > "$T/p/y.sh"
out="$(bash "$CHECK" "$T/p" 2>&1)"; rc=$?
verde test_star_se_ignora
}

# Directorio vacío: un verde sin mirar nada es rojo.
mkdir -p "$T/vacio"
bash "$CHECK" "$T/vacio" >/dev/null 2>&1; rc=$?
if [ $rc -eq 1 ]; then ok dir_sin_sh_es_rojo; else bad "dir_sin_sh_es_rojo (rc=$rc)"; fi

# El repo real pasa.
out="$(bash "$CHECK" 2>&1)"; rc=$?
if [ $rc -eq 0 ]; then ok repo_real_pasa; else bad "repo_real_pasa (rc=$rc out=$out)"; fi

echo "test-check-hooks-lint: $PASS pass, $FAIL fail"
[ "$FAIL" -eq 0 ]
