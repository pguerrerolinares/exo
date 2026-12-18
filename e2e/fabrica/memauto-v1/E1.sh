#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E1 — sesión sin SessionEnd: la siguiente sesión que arranca la entierra en la KB.
. "$(dirname "$0")/comun.sh"
entorno 1
sA=$(uuidgen); sB=$(uuidgen)
mkdir -p "$T/repo/src"; echo uno > "$T/repo/src/a.txt"
ev_start "$sA"
ev_edit  "$sA" "$T/repo/src/a.txt"
git -C "$T/repo" add -- src/a.txt && git -C "$T/repo" commit -q -m 'arregla el parser de fechas' -- src/a.txt
ev_stop  "$sA" 'Arreglé el parser de fechas: el bug era el offset UTC.'
# Sin SessionEnd. La sesión queda ociosa (umbral 1 s).
espera_pared 2
ev_start "$sB"
espera_hasta 15 hay_cabecera "$sA" || nota "a los 15 s no hay cabecera de sA"
F="$(BANDEJA)"
echo "----- $F"; cat "$F" 2>&1; echo "----- git log"; git -C "$T/kb" log --oneline -- log/sesiones-ana.md
echo "----- status"; git -C "$T/kb" status --porcelain; echo "----- libro"; cat "$T/state/memoria-log.jsonl" 2>&1

comprueba "la bandeja existe" test -f "$F"
comprueba "frontmatter con tier: log" bash -c "awk 'NR==1&&/^---/{d=1;next} d&&/^---/{exit} d' '$F' | grep -q '^tier: log'"
comprueba "exactamente una cabecera ## con el sid8 de sA" test "$(cabeceras_de "$sA")" -eq 1
E="$(entrada_de "$sA")"
comprueba "bajo la cabecera: 'arregla el parser de fechas'" grep -q 'arregla el parser de fechas' <<<"$E"
comprueba "bajo la cabecera: 'offset UTC'" grep -q 'offset UTC' <<<"$E"
comprueba "≥1 commit toca la bandeja" test "$(git -C "$T/kb" log --oneline -- log/sesiones-ana.md | wc -l)" -ge 1
espera_hasta 5 test -z "$(git -C "$T/kb" status --porcelain)"
comprueba "git status --porcelain vacío" test -z "$(git -C "$T/kb" status --porcelain)"
comprueba "todos los exo hook salieron con 0" test "$HOOKS_MAL" -eq 0
fin
