#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E14 — ocho cierres simultáneos y un index.lock ajeno: todo apuntado y commiteado.
. "$(dirname "$0")/comun.sh"
entorno 3600
install -m 755 "$W/plugins/exo/scripts/kb-precommit.sh" "$T/kb/.git/hooks/pre-commit"
SIDS=()
for i in $(seq 1 8); do
  s=$(uuidgen); SIDS+=("$s")
  ev_start "$s"; ev_edit "$s" "$T/repo/src/f$i.txt"; ev_stop "$s" "cierre $i"
done
for s in "${SIDS[@]}"; do
  ( printf '%s' "$(jq -cn --arg s "$s" --arg c "$T/repo" '{session_id:$s,cwd:$c,hook_event_name:"SessionEnd",reason:"prompt_input_exit"}')" \
      | exo hook claude SessionEnd >/dev/null 2>>"$T/hooks.err"; echo $? > "$T/end-$s.rc" ) &
done
wait
ENDS_MAL=0; for s in "${SIDS[@]}"; do [ "$(cat "$T/end-$s.rc")" = 0 ] || ENDS_MAL=$((ENDS_MAL+1)); done
falsos() { [ -f "$(LIBRO)" ] || { echo 0; return; }; grep -c '"commit":false' "$(LIBRO)" || true; }
_ocho() { [ "$(cabeceras_total)" = 8 ] && [ "$(cabeceras_head)" = 8 ] && kb_limpia; }
espera_hasta 30 _ocho || nota "a los 30 s no están las 8 en disco y en HEAD con la KB limpia"
echo "tras los 8: disco=$(cabeceras_total) HEAD=$(cabeceras_head) commit:false=$(falsos) status=[$(git -C "$T/kb" status --porcelain)]"
comprueba "8 cabeceras en disco" test "$(cabeceras_total)" -eq 8
comprueba "8 cabeceras en HEAD" test "$(cabeceras_head)" -eq 8
comprueba "git status --porcelain vacío" kb_limpia
comprueba "0 asientos con commit false" test "$(falsos)" -eq 0
comprueba "los 8 SessionEnd simultáneos salieron con 0" test "$ENDS_MAL" -eq 0

echo "== bloqueo ajeno del índice"
s9=$(uuidgen)
touch "$T/kb/.git/index.lock"
sesion_completa "$s9" 'cierre 9' "$T/repo/src/f9.txt"
sleep 1.5; mv "$T/kb/.git/index.lock" "$T/lock.viejo"
_nueve() { [ "$(cabeceras_total)" = 9 ] && [ "$(cabeceras_head)" = 9 ] && kb_limpia; }
espera_hasta 15 _nueve || nota "a los 15 s no están las 9 en disco y en HEAD con la KB limpia"
TJ="$(tasa)"; echo "$TJ"
echo "tras el bloqueo: disco=$(cabeceras_total) HEAD=$(cabeceras_head) status=[$(git -C "$T/kb" status --porcelain)] asiento9=$(ultimo_asiento "$s9")"
comprueba "9 cabeceras en disco" test "$(cabeceras_total)" -eq 9
comprueba "9 cabeceras en HEAD" test "$(cabeceras_head)" -eq 9
comprueba "git status --porcelain vacío" kb_limpia
comprueba "asiento de la novena con commit true" jq -e '.commit == true' <<<"$(ultimo_asiento "$s9")"
comprueba "tasa: sesiones_con_trabajo == 9" jq -e '.data.sesiones_con_trabajo == 9' <<<"$TJ"
comprueba "tasa: auto == 9" jq -e '.data.auto == 9' <<<"$TJ"
comprueba "todos los exo hook salieron con 0" test "$HOOKS_MAL" -eq 0
fin
