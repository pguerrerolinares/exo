#!/usr/bin/env bash
# Congelados de un plan de fábrica: entre el commit que añadió el plan y el árbol de trabajo
# ningún fichero de `congelados` cambia, lo haya cambiado un arreglo o lo haya traído una
# mezcla, y la rama no lleva mezclado nada de fuera de la versión.
#
#   e2e/fabrica/congelados.sh .fabrica/plan-<versión>.json
#
# Es la medida del evaluador (un diff de árbol contra un commit anterior a la versión): a ese
# diff le da igual quién trajo el cambio, así que aquí no hay descuento por «vino de la
# principal». La principal se mezcla al abrir el PR, con la versión ya evaluada; mezclada antes,
# todo lo que trae cuenta como tocado y solo se arregla sacando la mezcla de la rama.
#
# Mira el árbol de trabajo, no HEAD: se corre ANTES de commitear un arreglo y antes de mezclar.
# Sale con 0 si la versión no ha tocado ninguno; con 1 y la lista si lo ha hecho; con 2 si no
# puede medir. Los ficheros nuevos dentro de un directorio congelado no cuentan.
set -uo pipefail

PLAN="${1:?uso: congelados.sh .fabrica/plan-<versión>.json}"
W="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 2
BASE="$(git -C "$W" log --diff-filter=A --format=%H -1 -- "$PLAN")"
[ -n "$BASE" ] || { echo "no encuentro el commit que añadió $PLAN" >&2; exit 2; }
mapfile -t CONGELADOS < <(jq -r '.congelados[]' "$W/$PLAN") || exit 2
[ "${#CONGELADOS[@]}" -gt 0 ] || { echo "$PLAN no trae congelados" >&2; exit 2; }

TOCADOS=0
echo "congelados de $PLAN contra ${BASE:0:7}"

# Una mezcla es de fuera si lo que trae no nació del plan (la principal, otra campaña). Las
# ramas de tarea de la propia versión descienden del plan y no cuentan. `--ancestry-path` deja
# solo las mezclas hechas en la versión: las que la principal ya llevaba dentro no se listan.
while read -r mezcla padres; do
  [ -n "$mezcla" ] || continue
  for p in ${padres#* }; do
    git -C "$W" merge-base --is-ancestor "$BASE" "$p" && continue
    echo "  MEZCLA  ${mezcla:0:7} trae ${p:0:7}, que no es de la versión (sácala: git rebase --onto ${mezcla:0:7}^ ${mezcla:0:7})"
    TOCADOS=$((TOCADOS + 1))
  done
done < <(git -C "$W" rev-list --merges --parents --ancestry-path "$BASE..HEAD")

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
    echo "  TOCADO  $f"; TOCADOS=$((TOCADOS + 1))
  done < <(git -C "$W" diff --no-renames --name-only --diff-filter=MDT "$BASE" -- "$ruta")
done

if [ "$TOCADOS" -eq 0 ]; then echo "CONGELADOS INTACTOS"; exit 0; fi
echo "CONGELADOS TOCADOS: $TOCADOS (un fichero se devuelve con: git checkout ${BASE:0:7} -- <fichero>; lo que trajo una mezcla, sacando la mezcla)"
exit 1
