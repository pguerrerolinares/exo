#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E9 — captura apagada por config: la KB no recibe nada y la tasa sigue midiendo.
. "$(dirname "$0")/comun.sh"
entorno 1
printf '\n[captura]\nactiva = false\n' >> "$T/home/.exo/config.toml"
sI=$(uuidgen); C0=$(commits_kb)
sesion_completa "$sI" 'Cambié a.txt con la captura apagada.'
espera_asentada 15 "$sI"
TJ="$(tasa)"; echo "$TJ"; C1=$(commits_kb)
comprueba "ninguna cabecera con el sid8 de sI en kb/log/" sin_cabecera_en_log "$sI"
comprueba "sin commits nuevos en la KB ($C0 → $C1)" test "$C0" -eq "$C1"
comprueba "data.activa == false" jq -e '.data.activa == false' <<<"$TJ"
comprueba "data.sesiones_con_trabajo == 1" jq -e '.data.sesiones_con_trabajo == 1' <<<"$TJ"
comprueba "data.con_memoria == 0" jq -e '.data.con_memoria == 0' <<<"$TJ"
comprueba "data.razones.desactivada == 1" jq -e '.data.razones.desactivada == 1' <<<"$TJ"
fin
