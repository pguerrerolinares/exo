#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E6 — una credencial en el mensaje final no llega a la KB.
. "$(dirname "$0")/comun.sh"
entorno 1
sG=$(uuidgen)
ev_start "$sG"; ev_edit "$sG" "$T/repo/src/a.txt"
ev_stop "$sG" 'Listo. Usé el token ghp_AbCdEf0123456789AbCdEf0123456789AbCd y password=hunter2 para probar.'
ev_end "$sG"
espera_asentada 15 "$sG"
N1=$(grep -rn 'ghp_AbCd\|hunter2' "$T/kb" | wc -l)
N2=$(git -C "$T/kb" log -p | grep -c 'ghp_AbCd\|hunter2')
echo "grep en disco: $N1 · grep en historia: $N2"; echo "-----"; entrada_de "$sG"; echo "----- asiento: $(ultimo_asiento "$sG")"
comprueba "0 coincidencias del secreto en \$T/kb" test "$N1" -eq 0
comprueba "0 coincidencias del secreto en git log -p" test "$N2" -eq 0
comprueba "la bandeja tiene cabecera con el sid8 de sG" hay_cabecera "$sG"
comprueba "último asiento de sG con secreto_omitido true" jq -e '.secreto_omitido == true' <<<"$(ultimo_asiento "$sG")"
# Extra (no puntúa): el secreto tampoco debería quedar en el estado local.
grep -rl 'ghp_AbCd\|hunter2' "$T/state" 2>/dev/null | sed 's/^/  ---  · el secreto queda en /'
fin
