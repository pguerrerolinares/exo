#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E3 — sesión documentada a mano: sin entrada automática y la tasa la cuenta como manual.
. "$(dirname "$0")/comun.sh"
entorno 1
sD=$(uuidgen)
ev_start "$sD"; ev_edit "$sD" "$T/repo/src/a.txt"
printf '## %s — decisión de prueba\nSe decide usar la bandeja por autor.\nMotivo: evita conflictos de merge.\n' "$(date -u +%F)" > "$T/m.md"
CMD="exo write append --create --from $T/m.md kbprueba/log/manual-bitacora"
( cd "$T/repo" && $CMD ); RCW=$?
echo "exo write append --create → rc=$RCW"
git -C "$T/kb" add -- log/manual-bitacora.md && git -C "$T/kb" commit -q -m 'docs(kb): manual' -- log/manual-bitacora.md
ev_bash "$sD" "$CMD"
ev_stop "$sD" 'Documenté la decisión a mano.'; ev_end "$sD"
espera_asentada 15 "$sD"
TJ="$(tasa)"; echo "$TJ"
ls "$T/state/sessions/" 2>&1
comprueba "exo write append --create salió con 0" test "$RCW" -eq 0
comprueba "ninguna mención del sid8 de sD en la bandeja" test "$(veces "$(sid8 "$sD")" "$(BANDEJA)")" -eq 0
comprueba "existe sessions/claude-<sD>.jsonl.kb-escrita.ok" test -e "$T/state/sessions/claude-$sD.jsonl.kb-escrita.ok"
comprueba "tasa: data.manual ≥ 1" jq -e '.data.manual >= 1' <<<"$TJ"
comprueba "tasa: con_memoria == sesiones_con_trabajo" jq -e '.data.con_memoria == .data.sesiones_con_trabajo' <<<"$TJ"
fin
