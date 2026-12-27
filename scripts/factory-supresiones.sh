#!/usr/bin/env bash
# factory-supresiones.sh — lo que un PR apaga, sacado del diff y no del agente.
#
# Un gate se salta de dos maneras: callando el aviso (`noqa`, `type: ignore`,
# `skip`, `xfail`, `eslint-disable`…) o quitando el test que lo vigila. Este
# script lista las dos cosas en markdown para el cuerpo del PR, y aparte las
# capturas de referencia (Roborazzi) que cambian: regrabarlas también pone en
# verde un test que fallaba. Es informativo:
# no bloquea nada, porque una supresión puede ser legítima y un test renombrado
# sale como quitado. Quien decide es quien revisa el PR.
#
# Uso: scripts/factory-supresiones.sh <repo git> <base> <head>
# Salida: 0 siempre que pudo leer el diff (haya o no hallazgos) · 2 si no pudo.
set -uo pipefail

[ $# -eq 3 ] || { echo "uso: factory-supresiones.sh <repo git> <base> <head>" >&2; exit 2; }
# quotePath=false: sin él, «año.py» sale como "a\303\261o.py". --no-color y
# --no-ext-diff: con `color.ui=always` o un diff externo en la config de quien
# lo corre, las líneas no empiezan por «+» y el script diría «ninguna».
DIFF="$(git -C "$1" -c core.quotePath=false diff --no-color --no-ext-diff --no-renames -U0 "$2" "$3" --)" \
  || { echo "factory-supresiones: no pude leer el diff $2..$3" >&2; exit 2; }

CAPTURAS="$(git -C "$1" -c core.quotePath=false diff --no-color --no-ext-diff --no-renames --name-status "$2" "$3" -- ':(glob)**/src/test/**/*.png')" \
  || { echo "factory-supresiones: no pude leer las capturas de $2..$3" >&2; exit 2; }

# Python · tests de Python · JS/TS · Rust · Go · shell · Kotlin y Android.
B='(^|[^[:alnum:]_.])'
MARCAS='#[[:space:]]*noqa|type:[[:space:]]*ignore|pyright:[[:space:]]*ignore|#[[:space:]]*nosec|pragma:[[:space:]]*no cover'
MARCAS="$MARCAS|mark\\.(skip|xfail)|pytest\\.(skip|xfail)\\(|unittest\\.skip|@skip(If|Unless)?\\(|skipTest\\("
MARCAS="$MARCAS|eslint-disable|@ts-(ignore|expect-error|nocheck)|[[:space:]]as any([^[:alnum:]_]|\$)"
MARCAS="$MARCAS|$B(it|test|describe)(\\.[a-z]+)*\\.(skip|only|todo|fixme)([^[:alnum:]_]|\$)|$B(xit|xtest|xdescribe|fit|fdescribe)\\("
MARCAS="$MARCAS|#!?\\[(ignore|allow\\()|//[[:space:]]*nolint|\\.Skip(Now|f)?\\(|shellcheck disable"
MARCAS="$MARCAS|@(file:)?([[:alnum:]_]+\\.)*(Ignore|Disabled|Suppress|SuppressLint|SuppressWarnings)([^[:alnum:]_]|\$)|//[[:space:]]*noinspection|tools:ignore="

# Tres pasos: awk numera las líneas añadidas, grep -E filtra y awk da formato.
# Pasar el patrón a awk con -v se come las barras invertidas, el awk falla y el
# diff parece limpio. Se filtra la línea entera y se recorta después: la marca
# suele ir al final. La cabecera «+++ fichero» solo se lee entre «diff --git» y
# el primer «@@»: una línea añadida que empiece por «++ » no es una cabecera.
# Tras un nombre con espacios git pone un tabulador. La prosa (.md, .rst, .txt)
# no suprime nada.
ANADIDAS="$(awk '
  /^diff --git / { cab = 1; next }
  cab && /^\+\+\+ / { f = $0; sub(/^\+\+\+ (b\/)?/, "", f); sub(/\t$/, "", f); next }
  /^@@/      { cab = 0; match($0, /\+[0-9]+/); n = substr($0, RSTART + 1, RLENGTH - 1) - 1; next }
  cab        { next }
  /^\+/      { n++; if (f !~ /\.(md|rst|txt)$/) printf "%s:%d\t%s\n", f, n, substr($0, 2) }
' <<<"$DIFF")" || { echo "factory-supresiones: no pude recorrer el diff" >&2; exit 2; }
SUPR="$(grep -E -- "$MARCAS" <<<"$ANADIDAS")"; rc=$?
[ "$rc" -le 1 ] || { echo "factory-supresiones: el patrón de marcas no es válido" >&2; exit 2; }
[ -z "$SUPR" ] || SUPR="$(awk '{
  i = index($0, "\t"); l = substr($0, i + 1); gsub(/`/, "", l); sub(/^[[:space:]]+/, "", l)
  if (length(l) > 120) l = substr(l, 1, 60) " … " substr(l, length(l) - 55)
  printf "- \x60%s\x60 \x60%s\x60\n", substr($0, 1, i - 1), l }' <<<"$SUPR")"

# Nombres de test que desaparecen y no vuelven a aparecer en lo añadido. En
# Rust el nombre no lleva prefijo: es el `fn` que sigue a un `#[test]`. En Kotlin
# tampoco, y al renombrar uno su `@Test` no sale en el diff: valen las funciones
# públicas y sin parámetros de los ficheros de test.
nombres() { # nombres <+|->
  local lineas; lineas="$(grep -E "^\\$1" <<<"$DIFF" | grep -vE '^(\+\+\+|---) ')"
  {
    grep -oE "(def|fn|func)[[:space:]]+(test_[[:alnum:]_]+|Test[[:alnum:]_]+)|$B(it|test)(\\.[a-z]+)*\\([\"'\`][^\"'\`]+" <<<"$lineas" \
      | sed -E "s/^(def|fn|func)[[:space:]]+//; s/^.?(it|test)(\\.[a-z]+)*\\([\"'\`]//"
    awk '/#\[[a-z_:]*test/ { t = 4 }
         t && match($0, /fn[[:space:]]+[A-Za-z0-9_]+/) { s = substr($0, RSTART, RLENGTH); sub(/^fn[[:space:]]+/, "", s); print s; t = 0 }
         t { t-- }' <<<"$lineas"
    awk -v s="$1" '/^diff --git / { kt = /src\/(test|androidTest)\/.*\.kt"?$/; next }
         kt && substr($0, 1, 1) == s && !/^.[[:space:]]*\/\/|private / && match($0, /fun (`[^`]+`|[[:alnum:]_]+)\(\)/) {
           n = substr($0, RSTART + 4, RLENGTH - 6); gsub(/`/, "", n); print n }' <<<"$DIFF"
  } | sort -u
}
QUITADOS="$(comm -23 <(nombres -) <(nombres +))"
# Quitar o comentar solo el `@Test` apaga el test y deja la función donde estaba.
# Sin restar los añadidos: un test nuevo taparía al apagado.
SIN_TEST="$(awk '
  /^diff --git / { f = $0; sub(/^.* b\//, "", f); sub(/"$/, "", f); kt = f ~ /src\/(test|androidTest)\/.*\.kt$/; next }
  kt && /^[-+][[:space:]]*@([[:alnum:]_]+\.)*Test([^[:alnum:]_]|$)/ { if (/^-/) q[f]++; else m[f]++ }
  END { for (f in q) printf "%s: %d @Test quitados y %d añadidos\n", f, q[f], m[f] }' <<<"$DIFF" | sort)"
QUITADOS="$(printf '%s\n%s' "$QUITADOS" "$SIN_TEST" | sed '/^$/d')"

# El cuerpo de un PR tiene tope de tamaño: una lista sin fin haría fallar el
# `gh pr create` y un aviso acabaría bloqueando.
TOPE=40
recorta() { # recorta <lista>
  local n; n="$(grep -c '' <<<"$1")"
  head -n "$TOPE" <<<"$1"
  [ "$n" -le "$TOPE" ] || echo "- … y $((n - TOPE)) más: mira el diff."
}

echo "## Supresiones y tests quitados"
echo
echo "Lo saca un script del diff, no el agente. No bloquea: es para quien revisa."
echo
if [ -n "$SUPR" ]; then
  echo "Líneas añadidas que apagan un aviso o un test:"
  echo
  recorta "$SUPR"
else
  echo "- Supresiones nuevas: ninguna."
fi
if [ -n "$QUITADOS" ]; then
  echo
  echo "Tests que ya no están con ese nombre (quitados o renombrados):"
  echo
  recorta "$(while IFS= read -r t; do printf -- '- \x60%s\x60\n' "$t"; done <<<"$QUITADOS")"
else
  echo "- Tests quitados: ninguno."
fi

echo
echo "## Capturas de referencia (Roborazzi) que cambian"
echo
if [ -n "$CAPTURAS" ]; then
  echo "Son $(grep -c '' <<<"$CAPTURAS"). El antes y el después se ven en «Files changed»."
  echo
  recorta "$(while IFS=$'\t' read -r e f; do
    case "$e" in A) e=nueva ;; D) e=borrada ;; *) e=cambiada ;; esac
    printf -- '- \x60%s\x60 (%s)\n' "$f" "$e"; done <<<"$CAPTURAS")"
else
  echo "- Ninguna."
fi
