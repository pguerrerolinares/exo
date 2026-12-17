#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E2 — cierre limpio: SessionEnd rápido y la memoria escrita en segundos.
. "$(dirname "$0")/comun.sh"
entorno 3600
sC=$(uuidgen)
ev_start "$sC"; ev_edit "$sC" "$T/repo/src/a.txt"; ev_stop "$sC" 'Cierre limpio: dejé el módulo de fechas probado.'
J="$(jq -cn --arg s "$sC" --arg c "$T/repo" '{session_id:$s,cwd:$c,hook_event_name:"SessionEnd",reason:"prompt_input_exit"}')"
t0=$(mono_ms)
SALIDA="$(printf '%s' "$J" | exo hook claude SessionEnd 2>"$T/end.err")"; RCEND=$?
MS=$(( $(mono_ms) - t0 ))
echo "SessionEnd: rc=$RCEND, ${MS} ms, stdout=${#SALIDA} bytes"
comprueba "SessionEnd sale con 0" test "$RCEND" -eq 0
comprueba "SessionEnd tarda < 1500 ms (${MS} ms)" test "$MS" -lt 1500
comprueba "SessionEnd sin stdout" test -z "$SALIDA"
_listo() { hay_cabecera "$sC" && [ "$(git -C "$T/kb" log --oneline -- log/sesiones-ana.md | wc -l)" -ge 1 ]; }
espera_hasta 15 _listo
echo "-----"; cat "$(BANDEJA)" 2>&1 | tail -12; git -C "$T/kb" log --oneline -- log/sesiones-ana.md
comprueba "en ≤15 s hay cabecera ## con el sid8 de sC" hay_cabecera "$sC"
comprueba "hay un commit en la KB que toca la bandeja" test "$(git -C "$T/kb" log --oneline -- log/sesiones-ana.md | wc -l)" -ge 1
fin
