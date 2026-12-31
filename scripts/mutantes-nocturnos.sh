#!/usr/bin/env bash
# cargo-mutants solo sobre las líneas de engine/src que entraron en HEAD desde
# una base. Lo lanza a mano el workflow mutantes-nocturnos.yml, que hasta
# 2026-12 corría cada noche; de ahí el nombre. Rojo = entró código cuyos
# tests no cazan un mutante (o el baseline ya estaba rojo).
#
# Uso: mutantes-nocturnos.sh base <ultimo_verde|-> <corte_iso>
#        Imprime la base del diff. <ultimo_verde>: headSha de la última corrida
#        verde, o la base que se pidió al lanzar; si falta o no es ancestro de HEAD (historia reescrita), la base
#        es el último commit anterior a <corte_iso>.
#      mutantes-nocturnos.sh veredicto <exit_de_cargo_mutants>
#        Traduce el exit de cargo-mutants (src/exit_code.rs de 27.1.0) a
#        verde (0) o rojo (1). Timeout (3) cuenta como cazado.
#      mutantes-nocturnos.sh run <ultimo_verde|-> <corte_iso> [<jobs>]
#        base + diff de engine/src + cargo mutants --in-diff + veredicto.
#      mutantes-nocturnos.sh hermanos <raiz_repo> <dir>
#        Enlaza en <dir> cada entrada de la raíz del repo salvo engine/ y .git.
#        cargo-mutants copia solo engine/ a <TMPDIR>/cargo-mutants-*.tmp/, y
#        los tests que leen `CARGO_MANIFEST_DIR/../plugins/...` o `../scripts/`
#        caían en el baseline (#303). Con TMPDIR=<dir>, `..` de la copia vuelve
#        a tener a sus hermanos. Depende del layout de la copia de 27.1.0.
#      mutantes-nocturnos.sh aviso <rojo|verde> <url_corrida> [<mutants.out>]
#        rojo: abre una issue con la etiqueta `mutantes-nocturnos`, o comenta en
#        la que ya esté abierta (una sola issue por racha roja). verde: si hay
#        una abierta, la comenta y la cierra. Sin esto el job estuvo 44 noches
#        en rojo sin que nadie lo viera (#303). `GH` sustituye a `gh` en tests.
set -uo pipefail

base() {
  local verde="$1" corte="$2" b
  if [ "$verde" != "-" ] && [ -n "$verde" ] && git merge-base --is-ancestor "$verde" HEAD 2>/dev/null; then
    echo "$verde"; return 0
  fi
  [ "$verde" != "-" ] && [ -n "$verde" ] && echo "aviso: $verde no es ancestro de HEAD; base por fecha ($corte)" >&2
  b="$(git rev-list -1 --before="$corte" HEAD)"
  [ -n "$b" ] || { echo "sin commit anterior a $corte: no hay base" >&2; return 1; }
  echo "$b"
}

veredicto() {
  case "$1" in
    0) echo "verde: todos los mutantes cazados"; return 0 ;;
    3) echo "verde: todos cazados; alguno por timeout (cuenta como cazado)"; return 0 ;;
    2) echo "rojo: hay mutantes sin cazar (ver mutants.out/missed.txt)" ;;
    4) echo "rojo: los tests ya fallan sin mutar (baseline)" ;;
    5|6) echo "rojo: el diff no casa con el árbol o no se puede parsear (exit $1)" ;;
    *) echo "rojo: cargo-mutants salió con $1" ;;
  esac
  return 1
}

hermanos() {
  local raiz="$1" dir="$2" e n
  [ -d "$raiz/engine" ] || { echo "$raiz no tiene engine/: no es la raíz del repo" >&2; return 1; }
  [ -d "$dir" ] || { echo "$dir no existe" >&2; return 1; }
  for e in "$raiz"/* "$raiz"/.[!.]*; do
    [ -e "$e" ] || continue
    n="${e##*/}"
    case "$n" in engine|.git) continue ;; esac
    ln -s "$e" "$dir/$n" || return 1
    echo "hermano: $n"
  done
}

ETIQUETA="mutantes-nocturnos"

aviso() {
  local estado="$1" url="$2" out="${3:-}" gh="${GH:-gh}" abierta cuerpo sin
  case "$estado" in rojo|verde) ;; *) echo "estado '$estado': se espera rojo o verde" >&2; return 2 ;; esac
  abierta="$("$gh" issue list --label "$ETIQUETA" --state open --limit 1 --json number --jq '.[0].number // empty')" \
    || { echo "no se pudo listar issues" >&2; return 1; }
  if [ "$estado" = verde ]; then
    [ -n "$abierta" ] || { echo "verde y sin issue abierta: nada que hacer"; return 0; }
    "$gh" issue close "$abierta" --comment "Verde otra vez: $url" || { echo "no se pudo cerrar #$abierta" >&2; return 1; }
    echo "cerrada #$abierta"; return 0
  fi
  if [ -n "$out" ] && [ -s "$out/missed.txt" ]; then
    sin="$(head -n 30 "$out/missed.txt")"
    [ "$(wc -l < "$out/missed.txt")" -le 30 ] || sin="$sin"$'\n'"… (hay más: artefacto mutants-out)"
  else
    sin="(sin missed.txt: baseline rojo, timeout o fallo anterior a mutar; mira el log de la corrida)"
  fi
  # shellcheck disable=SC2016  # las comillas invertidas son markdown, no una expansión
  cuerpo="$(printf 'Corrida: %s\n\nMutantes sin cazar:\n\n```\n%s\n```\n' "$url" "$sin")"
  if [ -n "$abierta" ]; then
    "$gh" issue comment "$abierta" --body "$cuerpo" || { echo "no se pudo comentar #$abierta" >&2; return 1; }
    echo "comentada #$abierta"
  else
    "$gh" label create "$ETIQUETA" --color B60205 --description "El workflow de mutantes salió rojo" > /dev/null 2>&1 || true
    "$gh" issue create --label "$ETIQUETA" --title "mutantes en rojo" --body "$cuerpo" || { echo "no se pudo abrir la issue" >&2; return 1; }
    echo "issue abierta"
  fi
}

run() {
  local b raiz diff rc tmp
  b="$(base "$1" "$2")" || return 1
  raiz="$(git rev-parse --show-toplevel)" || return 1
  diff="$(mktemp)"
  git -C "$raiz" diff --relative=engine "$b" HEAD -- engine/src > "$diff"
  if [ ! -s "$diff" ]; then
    echo "verde: sin cambios en engine/src desde $b"; rm -f "$diff"; return 0
  fi
  echo "base $b; diff de $(grep -c '^+[^+]' "$diff") líneas añadidas en engine/src"
  tmp="$(mktemp -d)" || { rm -f "$diff"; return 1; }
  hermanos "$raiz" "$tmp" > /dev/null || { rm -rf "$diff" "$tmp"; return 1; }
  (cd "$raiz/engine" && TMPDIR="$tmp" cargo mutants --in-diff "$diff" -j "${3:-2}"); rc=$?
  rm -rf "$diff" "$tmp"
  veredicto "$rc"
}

case "${1:-}" in
  base) [ $# -eq 3 ] || { echo "uso: $0 base <ultimo_verde|-> <corte_iso>" >&2; exit 2; }; base "$2" "$3" ;;
  veredicto) [ $# -eq 2 ] || { echo "uso: $0 veredicto <exit>" >&2; exit 2; }; veredicto "$2" ;;
  hermanos) [ $# -eq 3 ] || { echo "uso: $0 hermanos <raiz_repo> <dir>" >&2; exit 2; }; hermanos "$2" "$3" ;;
  aviso) [ $# -ge 3 ] && [ $# -le 4 ] || { echo "uso: $0 aviso <rojo|verde> <url_corrida> [<mutants.out>]" >&2; exit 2; }; aviso "$2" "$3" "${4:-}" ;;
  run) [ $# -ge 3 ] || { echo "uso: $0 run <ultimo_verde|-> <corte_iso> [<jobs>]" >&2; exit 2; }; run "$2" "$3" "${4:-2}" ;;
  *) echo "uso: $0 base|veredicto|hermanos|aviso|run ..." >&2; exit 2 ;;
esac
