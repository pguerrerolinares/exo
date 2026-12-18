#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E16 — turno largo en curso tras un rato parada: no se apunta a medias; una sola entrada al terminar.
. "$(dirname "$0")/comun.sh"
reintenta_si_invalido "$0" "$@"
entorno 3
sV=$(uuidgen); sW=$(uuidgen)
ev_start "$sV"; ev_edit "$sV" "$T/repo/src/a.txt"; ev_stop "$sV" 'turno uno'
S1=$(date +%s)   # segundo (de pared) en que quedó el Stop de 'turno uno'
espera_pared 5   # la sesión supera el umbral de ociosidad (3 s) desde su último Stop
ev_edit "$sV" "$T/repo/src/c.txt"       # vuelve a trabajar, sin Stop
t0=$(mono_ms)
ev_start "$sW"; exo captura barre >/dev/null
DT=$(( $(mono_ms) - t0 )); echo "sW + barre a los ${DT} ms del Edit de c.txt"
[ "$DT" -lt 2000 ] || invalido "el guion tardó más de 2 s entre el Edit y el barrido"
# Si el reloj de pared retrocedió y para el producto han pasado < 3 s desde 'turno uno', la
# comprobación intermedia pasaría sin haber puesto a prueba el latido del journal.
OCIO=$(( $(date +%s) - S1 )); echo "para el reloj de pared han pasado ${OCIO} s desde el Stop de 'turno uno'"
[ "$OCIO" -ge 4 ] || invalido "el reloj de pared retrocedió: solo ${OCIO} s de ociosidad aparente (umbral 3)"
sleep 1
MEDIO=$(cabeceras_de "$sV"); echo "comprobación intermedia: $MEDIO cabeceras de sV"
comprueba "intermedia: ninguna cabecera con el sid8 de sV" test "$MEDIO" -eq 0
ev_stop "$sV" 'turno dos'; ev_end "$sV"
espera_hasta 15 hay_cabecera "$sV" || nota "a los 15 s no hay cabecera de sV"
F="$(BANDEJA)"; E="$(entrada_de "$sV")"; echo "-----"; cat "$F" 2>&1 | sed -n '/^## /,$p'
comprueba "final: exactamente una cabecera ## con el sid8 de sV" test "$(cabeceras_de "$sV")" -eq 1
comprueba "final: la cabecera no lleva 'tramo'" no_contiene "$(head -1 <<<"$E")" 'tramo'
comprueba "final: bajo ella 'turno dos'" contiene "$E" 'turno dos'
comprueba "final: bajo ella a.txt" contiene "$E" 'a\.txt'
comprueba "final: bajo ella c.txt" contiene "$E" 'c\.txt'
comprueba "final: 'turno uno' no aparece en el fichero" test "$(veces 'turno uno' "$F")" -eq 0
fin
