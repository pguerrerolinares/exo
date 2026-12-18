#!/usr/bin/env bash
# Congelados de un plan de fábrica: ningún fichero de `congelados` difiere de como estaba en el
# commit que añadió el plan, salvo que su contenido sea, tal cual, el de una rama mezclada
# después (la principal trae sus propios cambios y no son de la versión).
#
#   e2e/fabrica/congelados.sh .fabrica/plan-<versión>.json
#
# Mira el árbol de trabajo, no HEAD: se corre ANTES de commitear un arreglo.
# Sale con 0 si la versión no ha tocado ninguno; con 1 y la lista si lo ha hecho; con 2 si no
# puede medir. Los ficheros nuevos dentro de un directorio congelado no cuentan.
set -uo pipefail

PLAN="${1:?uso: congelados.sh .fabrica/plan-<versión>.json}"
W="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 2
BASE="$(git -C "$W" log --diff-filter=A --format=%H -1 -- "$PLAN")"
[ -n "$BASE" ] || { echo "no encuentro el commit que añadió $PLAN" >&2; exit 2; }
# Lo que entró de fuera: segundos padres de las mezclas hechas en la rama desde el plan.
mapfile -t MEZCLADOS < <(git -C "$W" rev-list --first-parent --merges --parents "$BASE..HEAD" \
  | awk '{ for (i = 3; i <= NF; i++) print $i }')
mapfile -t CONGELADOS < <(jq -r '.congelados[]' "$W/$PLAN") || exit 2
[ "${#CONGELADOS[@]}" -gt 0 ] || { echo "$PLAN no trae congelados" >&2; exit 2; }

de_una_mezcla() { # fichero → 0 si el árbol de trabajo lo tiene igual que una rama mezclada
  local m
  for m in "${MEZCLADOS[@]}"; do
    git -C "$W" diff --quiet "$m" -- "$1" && { echo "$m"; return 0; }
  done
  return 1
}

TOCADOS=0
echo "congelados de $PLAN contra ${BASE:0:7}"
for entrada in "${CONGELADOS[@]}"; do
  ruta="${entrada%% (*}"
  if [ "$ruta" = ".fabrica/arreglos.md" ]; then
    # De este solo se congelan las líneas INVARIANTE que ya tenía.
    while IFS= read -r linea; do
      grep -qxF -- "$linea" "$W/$ruta" && continue
      echo "  TOCADO  $ruta: falta «${linea:0:70}…»"; TOCADOS=$((TOCADOS + 1))
    done < <(git -C "$W" show "$BASE:$ruta" | grep INVARIANTE)
    continue
  fi
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    if m="$(de_una_mezcla "$f")"; then
      echo "  mezcla  $f (igual que en ${m:0:7}; no lo cambió la versión)"
    else
      echo "  TOCADO  $f"; TOCADOS=$((TOCADOS + 1))
    fi
  done < <(git -C "$W" diff --no-renames --name-only --diff-filter=MDT "$BASE" -- "$ruta")
done

if [ "$TOCADOS" -eq 0 ]; then echo "CONGELADOS INTACTOS"; exit 0; fi
echo "CONGELADOS TOCADOS: $TOCADOS (devuélvelos con: git checkout ${BASE:0:7} -- <fichero>)"
exit 1
