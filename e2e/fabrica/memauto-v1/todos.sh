#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# Corre todos los guiones de memauto-v1, uno tras otro, y resume.
# Sale con 0 solo si todos pasan. Uso: todos.sh [E1 E7 ...]   (sin argumentos: los 16)
cd "$(dirname "$0")" || exit 3
W="${EXO_W:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)}"
[ -x "$W/engine/target/debug/exo" ] || { echo "FALTA el binario: cargo build --manifest-path $W/engine/Cargo.toml" >&2; exit 3; }
LOGS="${GUIONES_LOGS:-$(mktemp -d "${TMPDIR:-/tmp}/memauto-logs-XXXXXX")}"; mkdir -p "$LOGS"
[ $# -gt 0 ] || set -- E1 E2 E3 E4 E5 E6 E7 E8 E9 E10 E11 E12 E13 E14 E15 E16
rojos=""
for g in "$@"; do
  bash "./$g.sh" > "$LOGS/$g.log" 2>&1; rc=$?
  printf '%-4s exit=%s\n' "$g" "$rc"
  if [ "$rc" -ne 0 ]; then rojos="$rojos $g"; grep -E '^  FALLA|NO VÁLIDO|NO CONCLUYENTE|FALTA|falló' "$LOGS/$g.log" | sed 's/^/       /'; fi
done
echo "salidas completas en $LOGS"
if [ -z "$rojos" ]; then echo "todos pasan"; exit 0; fi
echo "no pasan:$rojos"; exit 1
