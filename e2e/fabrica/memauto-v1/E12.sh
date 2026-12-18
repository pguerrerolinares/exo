#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E12 — sesión apuntada por ociosidad que luego se retoma: segundo tramo, sin duplicados.
. "$(dirname "$0")/comun.sh"
reintenta_si_invalido "$0" "$@"
entorno 1
sM=$(uuidgen)
ev_start "$sM"; ev_edit "$sM" "$T/repo/src/a.txt"; ev_stop "$sM" 'primer tramo'
S1=$(date +%s)   # segundo (de pared) en que quedó el Stop del primer tramo
espera_pared 2   # la sesión tiene que quedar ociosa de verdad (umbral 1 s)
exo captura barre >/dev/null
ev_edit "$sM" "$T/repo/src/b.txt"
# El producto separa tramos comparando marcas de tiempo de pared: si el reloj saltó atrás justo
# aquí y el Edit de b.txt cae en un segundo ≤ al del primer Stop, el recorrido no dice nada.
[ "$(date +%s)" -gt "$S1" ] || invalido "el reloj de pared retrocedió entre el primer tramo y el segundo"
ev_stop "$sM" 'segundo tramo'; ev_end "$sM"
_dos() { [ "$(cabeceras_de "$sM")" -ge 2 ]; }
espera_hasta 15 _dos || nota "a los 15 s no hay dos cabeceras de sM"
exo captura barre >/dev/null; exo captura barre >/dev/null
F="$(BANDEJA)"; echo "-----"; cat "$F" 2>&1 | sed -n '/^## /,$p'
E1="$(entrada_de "$sM" 1)"; E2="$(entrada_de "$sM" 2)"; TJ="$(tasa)"; echo "$TJ"
comprueba "exactamente dos cabeceras ## con el sid8 de sM" test "$(cabeceras_de "$sM")" -eq 2
comprueba "la segunda cabecera incluye 'tramo 2'" contiene "$(head -1 <<<"$E2")" 'tramo 2'
comprueba "'primer tramo' aparece una sola vez" test "$(veces 'primer tramo' "$F")" -eq 1
comprueba "'segundo tramo' aparece una sola vez" test "$(veces 'segundo tramo' "$F")" -eq 1
comprueba "b.txt aparece bajo la segunda cabecera" contiene "$E2" 'b\.txt'
comprueba "b.txt solo bajo la segunda cabecera" test "$(veces 'b\.txt' "$F")" -eq "$(grep -o 'b\.txt' <<<"$E2" | wc -l)"
comprueba "tasa: sesiones_con_trabajo == 1" jq -e '.data.sesiones_con_trabajo == 1' <<<"$TJ"
fin
