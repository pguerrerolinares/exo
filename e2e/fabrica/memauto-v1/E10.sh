#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E10 — el recordatorio de Stop: anuncia la captura, calla si ya se documentó, clásico sin engine nuevo.
. "$(dirname "$0")/comun.sh"
entorno 1
export REMIND_SENTINEL_DIR="$T/centinelas"; mkdir -p "$REMIND_SENTINEL_DIR"
for i in $(seq 1 80); do printf '{"type":"assistant","n":%d,"text":"línea de transcript"}\n' "$i"; done > "$T/t80.jsonl"
REMIND="$W/plugins/exo/scripts/document-remind.sh"
recuerda() { # sid → SAL, RCR
  SAL="$(jq -cn --arg s "$1" --arg t "$T/t80.jsonl" --arg c "$T/repo" \
    '{session_id:$s,transcript_path:$t,cwd:$c,hook_event_name:"Stop",stop_hook_active:false,last_assistant_message:"Hecho.",background_tasks:[]}' \
    | bash "$REMIND" 2>"$T/remind.err")"; RCR=$?
  MSJ="$(jq -r '.systemMessage // ""' <<<"$SAL" 2>/dev/null)"
}
sJ=$(uuidgen); sK=$(uuidgen); sL=$(uuidgen)
printf '%s' "$(jq -cn --arg s "$sJ" --arg t "$T/t80.jsonl" --arg c "$T/repo" '{session_id:$s,transcript_path:$t,cwd:$c,hook_event_name:"SessionStart",source:"startup"}')" | exo hook claude SessionStart >/dev/null; RJ0=$?
recuerda "$sJ"; SJ="$SAL"; MJ="$MSJ"; RJ=$RCR; echo "sJ rc=$RJ stdout: $SJ"
ev_start "$sK"; ev_edit "$sK" "$T/kb/log/una-nota.md"
recuerda "$sK"; SK="$SAL"; RK=$RCR; echo "sK rc=$RK stdout: $SK"
recuerda "$sL"; SL="$SAL"; ML="$MSJ"; RL=$RCR; echo "sL rc=$RL stdout: $SL"
comprueba "sJ: systemMessage contiene 'exo apuntará esta sesión'" grep -q 'exo apuntará esta sesión' <<<"$MJ"
comprueba "sJ: no contiene '¿Cierras sesión?'" no_contiene "$MJ" "¿Cierras sesión?"
comprueba "sK: stdout sin 'exo apuntará'" no_contiene "$SK" "exo apuntará"
comprueba "sK: stdout sin '¿Cierras sesión?'" no_contiene "$SK" "¿Cierras sesión?"
comprueba "sL: systemMessage contiene '¿Cierras sesión? Usa /document'" grep -q '¿Cierras sesión? Usa /document' <<<"$ML"
comprueba "los tres comandos salen con 0 ($RJ,$RK,$RL)" test "$RJ" -eq 0 -a "$RK" -eq 0 -a "$RL" -eq 0
fin
