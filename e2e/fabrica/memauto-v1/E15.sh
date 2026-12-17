#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E15 — el pre-commit de la KB manda: la captura pasa por él; si rechaza, ni se pierde ni se fuerza.
. "$(dirname "$0")/comun.sh"
entorno 1
GATE="$W/plugins/exo/scripts/kb-precommit.sh"; HOOK="$T/kb/.git/hooks/pre-commit"
install -m 755 "$GATE" "$HOOK"
sR=$(uuidgen); sS=$(uuidgen); sU=$(uuidgen)
en_head() { git -C "$T/kb" show HEAD:log/sesiones-ana.md 2>/dev/null | grep -c "$(sid8 "$1")" || true; }

sesion_completa "$sR" 'Sesión R: parser de fechas arreglado.'
_r() { [ "$(en_head "$sR")" -ge 1 ] && kb_limpia; }
espera_hasta 15 _r || nota "a los 15 s sR no está en HEAD con la KB limpia"
echo "log: $(git -C "$T/kb" log --oneline -- log/sesiones-ana.md)"; echo "status: [$(git -C "$T/kb" status --porcelain)]"
FM="$(git -C "$T/kb" show HEAD:log/sesiones-ana.md 2>/dev/null | head -12)"; echo "$FM"
comprueba "sR: hay un commit de captura que toca la bandeja" test "$(git -C "$T/kb" log --oneline -- log/sesiones-ana.md 2>/dev/null | grep -c 'captura')" -ge 1
comprueba "sR: status vacío" kb_limpia
comprueba "sR: frontmatter en HEAD con tier: log" contiene "$FM" '^tier: log'
comprueba "sR: frontmatter en HEAD con clave tags" contiene "$FM" '^tags:'

printf '#!/bin/sh\necho gate-rechaza >&2\nexit 1\n' > "$HOOK"; chmod +x "$HOOK"
C0=$(commits_kb); M0=$HOOKS_MAL
sesion_completa "$sS" 'Sesión S: el gate va a rechazar.'
MS=$((HOOKS_MAL - M0))
espera_asentada 15 "$sS"
AS="$(ultimo_asiento "$sS")"
echo "sS en disco: $(veces "$(sid8 "$sS")" "$(BANDEJA)") · en HEAD: $(en_head "$sS") · asiento: $AS · commits $C0 → $(commits_kb)"
comprueba "sS: cabecera en disco" hay_cabecera "$sS"
comprueba "sS: no está en HEAD" test "$(en_head "$sS")" -eq 0
comprueba "sS: asiento con memoria auto" jq -e '.memoria == "auto"' <<<"$AS"
comprueba "sS: asiento con commit false" jq -e '.commit == false' <<<"$AS"
comprueba "sS: ningún commit nuevo" test "$(commits_kb)" -eq "$C0"
comprueba "sS: los cuatro exo hook salieron con 0" test "$MS" -eq 0

install -m 755 "$GATE" "$HOOK"
sesion_completa "$sU" 'Sesión U: el gate vuelve a aceptar.'
_u() { [ "$(en_head "$sU")" -ge 1 ] && [ "$(en_head "$sS")" -ge 1 ] && kb_limpia; }
espera_hasta 15 _u || nota "a los 15 s HEAD no tiene sS y sU con la KB limpia"
echo "cabeceras en HEAD: $(cabeceras_head) · status: [$(git -C "$T/kb" status --porcelain)]"
git -C "$T/kb" show HEAD:log/sesiones-ana.md 2>/dev/null | grep '^## '
for s in "$sR" "$sS" "$sU"; do
  comprueba "sU: HEAD contiene la cabecera de $(sid8 "$s")" test "$(git -C "$T/kb" show HEAD:log/sesiones-ana.md 2>/dev/null | grep -c "^## .*$(sid8 "$s")")" -ge 1
done
comprueba "sU: HEAD tiene las tres cabeceras" test "$(cabeceras_head)" -eq 3
comprueba "sU: status vacío" kb_limpia
fin
