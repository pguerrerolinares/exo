#!/usr/bin/env bash
# E4 — sesión de pura consulta: no ensucia la KB ni infla el denominador.
. "$(dirname "$0")/comun.sh"
entorno 1
sE=$(uuidgen)
mkdir -p "$T/repo/src"; echo uno > "$T/repo/src/a.txt"
C0=$(commits_kb); N0=$(tasa | jq '.data.sesiones_con_trabajo')
ev_start "$sE"; ev_read "$sE" "$T/repo/src/a.txt"; ev_bash "$sE" 'ls'; ev_stop "$sE" 'El parser vive en src/a.txt.'; ev_end "$sE"
espera_asentada 15 "$sE"
TJ="$(tasa)"; echo "$TJ"; C1=$(commits_kb); N1=$(jq '.data.sesiones_con_trabajo' <<<"$TJ")
echo "commits KB: $C0 → $C1 · sesiones_con_trabajo: $N0 → $N1 · libro: $(asientos_de "$sE")"
comprueba "ninguna cabecera con el sid8 de sE en kb/log/" sin_cabecera_en_log "$sE"
comprueba "sin commits nuevos en la KB" test "$C0" -eq "$C1"
comprueba "sesiones_con_trabajo no aumenta" test "$N1" -le "$N0"
fin
