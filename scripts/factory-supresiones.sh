#!/usr/bin/env bash
# factory-supresiones.sh — lo que un PR apaga, sacado del diff y no del agente.
#
# Un gate se salta de dos maneras: callando el aviso (`noqa`, `type: ignore`,
# `skip`, `xfail`, `eslint-disable`…) o quitando el test que lo vigila. Este
# script lista las dos cosas en markdown para el cuerpo del PR. Es informativo:
# no bloquea nada, porque una supresión puede ser legítima y un test renombrado
# sale como quitado. Quien decide es quien revisa el PR.
#
# Uso: scripts/factory-supresiones.sh <repo git> <base> <head>
# Salida: 0 siempre que pudo leer el diff (haya o no hallazgos) · 2 si no pudo.
set -uo pipefail

[ $# -eq 3 ] || { echo "uso: factory-supresiones.sh <repo git> <base> <head>" >&2; exit 2; }
DIFF="$(git -C "$1" diff --no-renames -U0 "$2" "$3" --)" || { echo "factory-supresiones: no pude leer el diff $2..$3" >&2; exit 2; }

# Python · tests de Python · JS/TS · Rust · Go · shell.
MARCAS='#[[:space:]]*noqa|type:[[:space:]]*ignore|pyright:[[:space:]]*ignore|#[[:space:]]*nosec|pragma:[[:space:]]*no cover'
MARCAS="$MARCAS|pytest\\.mark\\.(skip|xfail)|pytest\\.(skip|xfail)\\(|unittest\\.skip"
MARCAS="$MARCAS|eslint-disable|@ts-(ignore|expect-error|nocheck)|[[:space:]]as any([^[:alnum:]_]|\$)|(^|[^[:alnum:]_])(it|test|describe)\\.(skip|only|todo)([^[:alnum:]_]|\$)"
MARCAS="$MARCAS|#\\[(ignore|allow\\()|//[[:space:]]*nolint|\\.Skip\\(|shellcheck disable"

# Dos pasos: awk numera las líneas añadidas y grep -E filtra. Pasar el patrón a
# awk con -v se come las barras invertidas, el awk falla y el diff parece limpio.
ANADIDAS="$(awk '
  /^\+\+\+ / { f = $0; sub(/^\+\+\+ (b\/)?/, "", f); next }
  /^@@/      { match($0, /\+[0-9]+/); n = substr($0, RSTART + 1, RLENGTH - 1) - 1; next }
  /^\+/      { n++; l = substr($0, 2); gsub(/`/, "", l); sub(/^[[:space:]]+/, "", l)
               printf "- \x60%s:%d\x60 \x60%s\x60\n", f, n, substr(l, 1, 120) }
' <<<"$DIFF")" || { echo "factory-supresiones: no pude recorrer el diff" >&2; exit 2; }
SUPR="$(grep -E -- "$MARCAS" <<<"$ANADIDAS")"; rc=$?
[ "$rc" -le 1 ] || { echo "factory-supresiones: el patrón de marcas no es válido" >&2; exit 2; }

# Nombres de test que desaparecen y no vuelven a aparecer en lo añadido.
nombres() { # nombres <+|->
  grep -E "^\\$1" <<<"$DIFF" | grep -vE '^(\+\+\+|---) ' \
    | grep -oE "(def|fn|func)[[:space:]]+(test_[[:alnum:]_]+|Test[[:alnum:]_]+)|(it|test)(\\.[a-z]+)?\\([\"'\`][^\"'\`]+" \
    | sed -E "s/^(def|fn|func)[[:space:]]+//; s/^(it|test)(\\.[a-z]+)?\\([\"'\`]//" | sort -u
}
QUITADOS="$(comm -23 <(nombres -) <(nombres +))"

echo "## Supresiones y tests quitados"
echo
echo "Lo saca un script del diff, no el agente. No bloquea: es para quien revisa."
echo
if [ -n "$SUPR" ]; then
  echo "Líneas añadidas que apagan un aviso o un test:"
  echo
  printf '%s\n' "$SUPR"
else
  echo "- Supresiones nuevas: ninguna."
fi
if [ -n "$QUITADOS" ]; then
  echo
  echo "Tests que ya no están con ese nombre (quitados o renombrados):"
  echo
  while IFS= read -r t; do printf -- '- \x60%s\x60\n' "$t"; done <<<"$QUITADOS"
else
  echo "- Tests quitados: ninguno."
fi
