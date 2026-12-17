#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E7 — dos personas, misma KB por git, mismo día: sin conflicto de merge en las bitácoras.
. "$(dirname "$0")/comun.sh"
entorno 1
CONFIG0="$EXO_CONFIG"; DB0="$T/home/.exo/index.db"
git clone -q --bare "$T/kb" "$T/kb.git"
persona() { # nombre  → exporta su HOME/config/estado
  export HOME="$T/$1/home" EXO_STATE_DIR="$T/$1/state" EXO_CONFIG="$T/$1/home/.exo/config.toml"
}
for p in ana bea; do
  mkdir -p "$T/$p/home/.exo"
  persona "$p"
  git config --global user.email "$p@example.com"; git config --global user.name "$p"
  git clone -q "$T/kb.git" "$T/$p/kb"
  sed -e "s|$T/kb|$T/$p/kb|" -e "s|$DB0|$T/$p/home/.exo/index.db|" "$CONFIG0" > "$EXO_CONFIG"
  cp "$DB0" "$T/$p/home/.exo/index.db"
  exo config | grep -q "kb.path *$T/$p/kb" || { exo config; echo "config de $p mal" >&2; exit 2; }
done
declare -A SID
for p in ana bea; do
  persona "$p"; SID[$p]=$(uuidgen)
  sesion_completa "${SID[$p]}" "Trabajo de $p en el parser."
done
for p in ana bea; do
  persona "$p"
  espera_hasta 15 hay_cabecera "${SID[$p]}" "$T/$p/kb/log/sesiones-$p.md" || nota "a los 15 s no hay entrada de $p en su clon"
done
persona ana; git -C "$T/ana/kb" push -q origin HEAD 2>&1 | tail -3
persona bea; PULL="$(git -C "$T/bea/kb" pull --no-rebase --no-edit origin HEAD 2>&1)"; RCP=$?
echo "pull de Bea rc=$RCP"; echo "$PULL" | tail -8; ls "$T/bea/kb/log/"
comprueba "el pull de Bea sale con 0" test "$RCP" -eq 0
comprueba "sin CONFLICT en su salida" no_contiene "$PULL" CONFLICT
for p in ana bea; do
  F="$T/bea/kb/log/sesiones-$p.md"
  comprueba "bea/kb/log/sesiones-$p.md existe" test -f "$F"
  comprueba "sesiones-$p.md tiene exactamente una cabecera ## de sesión" test "$(grep -c '^## ' "$F" 2>/dev/null || echo 0)" = 1
  comprueba "esa cabecera es la sesión de $p" hay_cabecera "${SID[$p]}" "$F"
done
fin
