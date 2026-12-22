#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E5 — máquina sin KB configurada: nada se rompe y la tasa dice `sin-kb`.
# Para ver si algo escribe fuera de $T, el recorrido corre en un namespace de montaje propio:
# el HOME real queda bajo un overlay (lo escrito cae en $T/fuera-home) y /tmp es un tmpfs vacío.
# $T vive en /dev/shm para quedar fuera de ambos. Sin `unshare`, cae a buscar ficheros nuevos.
HOME_REAL="${HOME_REAL:-$HOME}"
if [ -z "${E5_DENTRO:-}" ]; then
  TT="$(mktemp -d /dev/shm/memauto-XXXXXX 2>/dev/null || mktemp -d)"
  [ "${GUION_CONSERVA:-0}" = 1 ] || trap 'rm -rf "$TT"' EXIT
  mkdir -p "$TT/fuera-home" "$TT/wk"
  if unshare -rm true 2>/dev/null; then
    E5_DENTRO=ns T="$TT" HOME_REAL="$HOME_REAL" unshare -rm bash "$0"; exit $?
  else
    E5_DENTRO=plano T="$TT" HOME_REAL="$HOME_REAL" bash "$0"; exit $?
  fi
fi
. "$(dirname "$0")/comun.sh"
if [ "$E5_DENTRO" = ns ]; then
  mount -t overlay overlay -o "lowerdir=$HOME_REAL,upperdir=$T/fuera-home,workdir=$T/wk" "$HOME_REAL" \
    && mount -t tmpfs tmpfs /tmp || { echo "no pude montar el aislamiento" >&2; exit 2; }
fi
echo "T=$T (modo $E5_DENTRO)"
export HOME="$T/home" EXO_STATE_DIR="$T/state" EXO_CONFIG="$T/home/.exo/config.toml"
unset EXO_KB EXO_INDEX EXO_DB EXO_BIN EXO_CAPTURA HF_HOME
export PATH="$BIN_DIR:$PATH" EXO_CAPTURA_OCIOSA_S=1
mkdir -p "$HOME"
git config --global user.email ana@example.com; git config --global user.name Ana
git init -q "$T/repo" && GIT_AUTHOR_DATE=2020-01-01T00:00:00Z GIT_COMMITTER_DATE=2020-01-01T00:00:00Z \
  git -C "$T/repo" commit -q --allow-empty -m inicio
touch "$T/marca"
sF=$(uuidgen)
json_o_vacio() { [ -z "$1" ] || jq -e . >/dev/null 2>&1 <<<"$1"; }
SALIDAS_MAL=0
for paso in start edit stop end; do
  case $paso in
    start) ev_start "$sF";; edit) ev_edit "$sF" "$T/repo/src/a.txt";;
    stop) ev_stop "$sF" 'Cambié a.txt.';; end) ev_end "$sF";;
  esac
  echo "  $paso: rc=$RC stdout=${#OUT} bytes"
  json_o_vacio "$OUT" || { SALIDAS_MAL=$((SALIDAS_MAL+1)); echo "  stdout ni vacío ni JSON: ${OUT:0:200}"; }
done
espera_asentada 15 "$sF"
TJ="$(tasa)"; RCT=$?; echo "$TJ"
comprueba "los cuatro exo hook salen con 0" test "$HOOKS_MAL" -eq 0
comprueba "su stdout es vacío o JSON válido" test "$SALIDAS_MAL" -eq 0
comprueba "exo captura tasa --json sale con 0" test "$RCT" -eq 0
comprueba "data.sesiones_con_trabajo == 1" jq -e '.data.sesiones_con_trabajo == 1' <<<"$TJ"
comprueba "data.con_memoria == 0" jq -e '.data.con_memoria == 0' <<<"$TJ"
comprueba "data.razones[\"sin-kb\"] == 1" jq -e '.data.razones["sin-kb"] == 1' <<<"$TJ"
if [ "$E5_DENTRO" = ns ]; then
  FUERA="$( { find "$T/fuera-home" -mindepth 1; find /tmp -mindepth 1; } 2>/dev/null | head -20)"
else
  FUERA="$( { grep -rls "$sF" "$HOME_REAL/.exo" 2>/dev/null; find /tmp -maxdepth 1 -newer "$T/marca" -name "*$sF*"; } | head -20)"
fi
[ -n "$FUERA" ] && echo "escrito fuera de \$T: $FUERA"
comprueba "ningún fichero creado fuera de \$T" test -z "$FUERA"
fin
