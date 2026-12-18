#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E11 — 20 sesiones con la captura apagada y 20 encendida: el instrumento da el veredicto solo.
. "$(dirname "$0")/comun.sh"
tanda() { # omite_end_en_pares(0|1)
  local i s
  for i in $(seq 1 20); do
    s=$(uuidgen)
    ev_start "$s"; ev_edit "$s" "$T/repo/src/f$i.txt"; ev_stop "$s" "Sesión $i: ajusté f$i.txt y quedó probado."
    local ahora; ahora=$(date +%s); [ "$ahora" -gt "$PARED_MAX" ] && PARED_MAX=$ahora
    if [ "$1" = 1 ] && [ $((i % 2)) -eq 0 ]; then :; else ev_end "$s"; fi
  done
}
campo() { tasa | jq -r ".data.$1"; }
PARED_MAX=0
# Con umbral 0 el producto exige reloj_de_pared ≥ último Stop. Si el reloj saltó atrás durante la
# tanda, se espera a que alcance el máximo ya visto (con un reloj sano no espera nada).
alcanza_pared() { while [ "$(date +%s)" -lt "$PARED_MAX" ]; do sleep 0.1; done; }

echo "== Entorno A: EXO_CAPTURA=0"
entorno 0; TA="$T"; trap 'rm -rf "$TA" "${TB:-}"' EXIT; [ "${GUION_CONSERVA:-0}" = 1 ] && trap - EXIT
export EXO_CAPTURA=0
tanda 0
_a() { [ "$(campo sesiones_con_trabajo)" = 20 ]; }
espera_hasta 20 _a || nota "A: a los 20 s sesiones_con_trabajo != 20"
JA="$(tasa)"; echo "$JA"
comprueba "A: sesiones_con_trabajo == 20" jq -e '.data.sesiones_con_trabajo == 20' <<<"$JA"
comprueba "A: con_memoria == 0" jq -e '.data.con_memoria == 0' <<<"$JA"
comprueba "A: veredicto == invalidada" jq -e '.data.veredicto == "invalidada"' <<<"$JA"
HA=$HOOKS_MAL

echo "== Entorno B: captura por defecto"
unset EXO_CAPTURA
entorno 0; TB="$T"
[ "${GUION_CONSERVA:-0}" = 1 ] || trap 'rm -rf "$TA" "$TB"' EXIT
tanda 1
alcanza_pared
ev_start "$(uuidgen)"
_b() { [ "$(campo con_memoria)" = 20 ] && [ "$(cabeceras_total)" = 20 ]; }
espera_hasta 20 _b || nota "B: a los 20 s con_memoria != 20 o cabeceras != 20"
JB="$(tasa)"; echo "$JB"; echo "cabeceras en la bandeja: $(cabeceras_total)"
comprueba "B: sesiones_con_trabajo == 20" jq -e '.data.sesiones_con_trabajo == 20' <<<"$JB"
comprueba "B: con_memoria == 20" jq -e '.data.con_memoria == 20' <<<"$JB"
comprueba "B: auto == 20" jq -e '.data.auto == 20' <<<"$JB"
comprueba "B: veredicto == vigente" jq -e '.data.veredicto == "vigente"' <<<"$JB"
comprueba "B: exactamente 20 cabeceras ## en la bandeja" test "$(cabeceras_total)" -eq 20
comprueba "todos los exo hook salieron con 0" test "$HOOKS_MAL" -eq 0
fin
