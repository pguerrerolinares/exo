#!/usr/bin/env bash
# Prueba de que memauto-v1.sh muerde: rompe el barrendero a propósito (ignora los borradores
# no cerrados), recompila aparte y exige que el e2e falle en el paso A. Siempre revierte.
set -uo pipefail

AQUI="$(cd "$(dirname "$0")" && pwd)"
RAIZ="$(cd "$AQUI/../.." && pwd)"
PARCHE="$AQUI/mutantes/sin-ociosidad.patch"
OFFLINE=()
[ "${EXO_E2E_OFFLINE:-}" = 1 ] && OFFLINE=(--offline)

TMP="$(mktemp -d)"
APLICADO=0
revierte() {
  if [ "$APLICADO" = 1 ]; then
    git -C "$RAIZ" apply -R "$PARCHE" || echo "mutante: NO pude revertir el parche; revisa git -C $RAIZ status" >&2
  fi
  rm -rf "$TMP"
}
trap revierte EXIT

git -C "$RAIZ" apply --check "$PARCHE" || { echo "mutante: el parche no aplica sobre el árbol actual" >&2; exit 1; }
git -C "$RAIZ" apply "$PARCHE" || exit 1
APLICADO=1

CARGO_TARGET_DIR="$TMP/target" cargo build "${OFFLINE[@]}" --manifest-path "$RAIZ/engine/Cargo.toml" >&2 \
  || { echo "mutante: no compila" >&2; exit 1; }

EXO_E2E_BIN="$TMP/target/debug/exo" bash "$AQUI/memauto-v1.sh" >"$TMP/salida.log" 2>&1
RC=$?
cat "$TMP/salida.log"

if [ "$RC" -eq 0 ]; then
  echo "mutante: el e2e PASA con el barrendero roto: no muerde" >&2
  exit 1
fi
if ! grep -q '^FALLA: A:' "$TMP/salida.log"; then
  echo "mutante: el e2e falló, pero no en el paso A" >&2
  exit 1
fi
echo "MUTANTE CAZADO"
