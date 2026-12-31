#!/usr/bin/env bash
# factory-espejo.sh — crea o refresca el espejo de un repo de la fábrica.
#
# Es un repo bare con todas las ramas remotas en refs/remotes/origin/. HEAD apunta
# a la principal remota: sin un HEAD que resuelva, `tanda check` no corre en él.
#
# Uso: scripts/factory-espejo.sh <url> <espejo> <rama principal>
# Salida: 0 al día · 2 si no pudo.
set -uo pipefail
[ $# -eq 3 ] || { echo "uso: factory-espejo.sh <url> <espejo> <rama principal>" >&2; exit 2; }
# El límite va aquí y no en quien llama: matar este script dejaría vivo a su git, con la salida de quien espera.
red() { timeout --foreground --kill-after=10s "${FACTORY_NET_TIMEOUT:-10m}" git "$@" >&2; }
URL="$1" ESPEJO="$2" BASE="$3"
if [ -d "$ESPEJO" ]; then
  red -C "$ESPEJO" fetch -q --prune origin '+refs/heads/*:refs/remotes/origin/*' || exit 2
else
  if ! { git init -q --bare "$ESPEJO" && git -C "$ESPEJO" remote add origin "$URL" \
    && red -C "$ESPEJO" fetch -q origin '+refs/heads/*:refs/remotes/origin/*'; }; then
    rm -rf "$ESPEJO"; exit 2
  fi
fi
git -C "$ESPEJO" symbolic-ref HEAD "refs/remotes/origin/$BASE" || exit 2
git -C "$ESPEJO" rev-parse --verify -q HEAD >/dev/null || { echo "factory-espejo: no existe origin/$BASE" >&2; exit 2; }
