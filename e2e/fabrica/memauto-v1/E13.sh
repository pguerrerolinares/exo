#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E13 — dos KB en la misma máquina: el apunte de la sesión de la KB B acaba en la KB B, no en la A.
. "$(dirname "$0")/comun.sh"
entorno 1
CB="$T/home/.exo/kb-b.toml"
EXO_CONFIG="$CB" EXO_DB="$T/home/.exo/kb-b.db" exo init --kb "$T/kb-b" --name kbb >"$T/init-b.log" 2>&1 || { cat "$T/init-b.log"; echo "init de la KB B falló" >&2; exit 2; }
EXO_CONFIG="$CB" exo config | grep -q "kb.path *$T/kb-b" || { echo "kb-b.toml no apunta a kb-b" >&2; exit 2; }
CA0=$(commits_kb "$T/kb")
sP=$(uuidgen); sQ=$(uuidgen)
(
  export EXO_CONFIG="$CB"
  ev_start "$sP"; ev_edit "$sP" "$T/repo/src/a.txt"; ev_stop "$sP" 'trabajo de la KB B'
  exit "$HOOKS_MAL"
); HP=$?
espera_pared 2   # sP queda ociosa (umbral 1 s), sin SessionEnd
ev_start "$sQ"
FB="$T/kb-b/log/sesiones-ana.md"
espera_hasta 15 hay_cabecera "$sP" "$FB" || nota "a los 15 s no hay cabecera de sP en la KB B"
DONDE="$(grep -rl "$(sid8 "$sP")" "$T/kb" "$T/kb-b" 2>/dev/null)"
echo "grep -rl sid8(sP): ${DONDE:-<nada>}"; echo "kb A: $(git -C "$T/kb" log --oneline | head -3)"
echo "kb B bandeja: $(git -C "$T/kb-b" log --oneline -- log/sesiones-ana.md)"; cat "$FB" 2>&1 | sed -n '/^## /,$p'
comprueba "KB B: cabecera ## con el sid8 de sP" hay_cabecera "$sP" "$FB"
comprueba "KB B: bajo ella 'trabajo de la KB B'" contiene "$(entrada_de "$sP" 1 "$FB")" 'trabajo de la KB B'
comprueba "KB B: ≥1 commit toca la bandeja" test "$(git -C "$T/kb-b" log --oneline -- log/sesiones-ana.md 2>/dev/null | wc -l)" -ge 1
comprueba "el grep no devuelve nada bajo \$T/kb" no_contiene "$DONDE" "^$T/kb/"
comprueba "KB A sin commits nuevos" test "$(commits_kb "$T/kb")" -eq "$CA0"
comprueba "KB A con git status vacío" kb_limpia "$T/kb"
comprueba "todos los exo hook salieron con 0" test "$HOOKS_MAL" -eq 0 -a "$HP" -eq 0
fin
