#!/usr/bin/env bash
# E2E de memauto-v1: binario compilado, HOME/EXO_STATE_DIR temporales y payloads de hook
# reales por stdin. Sin red de modelo de lenguaje: no usa `claude -p`.
# Variables: EXO_E2E_BIN (otro binario), EXO_E2E_OFFLINE=1 (cargo --offline y HF sin red).
set -uo pipefail

AQUI="$(cd "$(dirname "$0")" && pwd)"
RAIZ="$(cd "$AQUI/../.." && pwd)"
HOME_REAL="${HOME:-}"

if [ -n "${EXO_E2E_BIN:-}" ]; then
  BIN="$EXO_E2E_BIN"
else
  CARGO_OFFLINE=()
  [ "${EXO_E2E_OFFLINE:-}" = 1 ] && CARGO_OFFLINE=(--offline)
  cargo build "${CARGO_OFFLINE[@]}" --manifest-path "$RAIZ/engine/Cargo.toml" >&2 || exit 1
  BIN="$RAIZ/engine/target/debug/exo"
fi
[ -x "$BIN" ] || { echo "e2e: no hay binario ejecutable en $BIN" >&2; exit 1; }
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
# El wrapper de ~/.local/bin depende de HOME: el binario bajo prueba va el primero.
mkdir -p "$T/bin" "$T/home" "$T/transcripts"
ln -s "$BIN" "$T/bin/exo"
export HOME="$T/home" EXO_STATE_DIR="$T/state" EXO_CONFIG="$T/home/.exo/config.toml"
unset EXO_KB EXO_INDEX EXO_DB EXO_BIN
export PATH="$T/bin:$PATH"
export EXO_CAPTURA_OCIOSA_S=1
export GIT_CONFIG_NOSYSTEM=1

fallos=0
fallo() { echo "FALLA: $*" >&2; fallos=$((fallos + 1)); }
aborta() { echo "e2e: $*" >&2; exit 1; }
paso() { echo "== $*"; }

git config --global user.email ana@example.com
git config --global user.name Ana

HF_USADO=0
if [ "${EXO_E2E_OFFLINE:-}" = 1 ]; then
  export HF_HUB_OFFLINE=1 HF_HOME="$HOME_REAL/.cache/huggingface"
  HF_USADO=1
fi
if ! exo init --kb "$T/kb" --name kbprueba >"$T/init.log" 2>&1; then
  if [ "$HF_USADO" = 0 ] && [ -d "$HOME_REAL/.cache/huggingface" ]; then
    echo "e2e: exo init no pudo bajar el modelo; reutilizo la caché $HOME_REAL/.cache/huggingface (solo lectura)" >&2
    export HF_HUB_OFFLINE=1 HF_HOME="$HOME_REAL/.cache/huggingface"
    rm -rf "$T/kb" "$T/home/.exo"
    exo init --kb "$T/kb" --name kbprueba >"$T/init.log" 2>&1 || { cat "$T/init.log" >&2; aborta "exo init falló"; }
  else
    cat "$T/init.log" >&2
    aborta "exo init falló"
  fi
fi

# Cinturón: nada de lo que sigue puede tocar wisdom-paul ni ~/.exo.
CFG="$(exo config --json)" || aborta "exo config falló"
KB="$(jq -r '.data.kb.path' <<<"$CFG")"
STATE="$(jq -r '.data.state.dir' <<<"$CFG")"
case "$KB" in "$T"/*) ;; *) aborta "la KB resuelta ($KB) no cuelga de $T" ;; esac
case "$STATE" in "$T"/*) ;; *) aborta "el state_dir ($STATE) no cuelga de $T" ;; esac

# `exo init` no instala el gate; las KB reales sí lo llevan.
install -m 755 "$RAIZ/plugins/exo/scripts/kb-precommit.sh" "$KB/.git/hooks/pre-commit" \
  || aborta "no pude instalar kb-precommit.sh"

REPO="$T/repo"
mkdir -p "$REPO/src"
git init -q "$REPO"
echo uno >"$REPO/src/a.txt"
git -C "$REPO" add src/a.txt
git -C "$REPO" commit -q -m "inicio"

BANDEJA="$KB/log/sesiones-ana.md"
LIBRO="$STATE/memoria-log.jsonl"
RC_HOOKS="$T/rc-hooks"
: >"$RC_HOOKS"

nuevo_sid() { cat /proc/sys/kernel/random/uuid 2>/dev/null || uuidgen; }

# hook <harness> <evento> <payload.json> <sid> [mensaje]: sustituye marcadores y lo manda por stdin.
hook() {
  local harness="$1" evento="$2" payload="$3" sid="$4" mensaje="${5:-}" cuerpo
  cuerpo="$(<"$AQUI/payloads/$payload")"
  cuerpo="${cuerpo//__SID__/$sid}"
  cuerpo="${cuerpo//__CWD__/$REPO}"
  cuerpo="${cuerpo//__KB__/$KB}"
  cuerpo="${cuerpo//__TMP__/$T}"
  cuerpo="${cuerpo//__NOTA__/$T/nota.md}"
  cuerpo="${cuerpo//__MENSAJE__/$mensaje}"
  local extra=()
  [ "$evento" = SessionStart ] && extra=(--min 0.18.0)
  printf '%s' "$cuerpo" | exo hook "$harness" "$evento" "${extra[@]}" >"$T/hook-out.json" 2>>"$T/hook-err.log"
  echo "$? $harness $evento $sid" >>"$RC_HOOKS"
}

# espera <segundos> <comando...>: reintenta cada 0,3 s hasta que el comando salga con 0.
espera() {
  local limite=$((SECONDS + $1)); shift
  until "$@"; do
    [ "$SECONDS" -lt "$limite" ] || return 1
    sleep 0.3
  done
}

tiene_cabecera() { grep -qs "^## .*sesión ${1:0:8} " "$BANDEJA"; }
kb_limpia() { [ -z "$(git -C "$KB" status --porcelain)" ]; }
hay_asiento() { jq -es --arg s "$1" 'any(.[]; .session_id == $s)' "$LIBRO" 2>/dev/null | grep -qx true; }

# ---------------------------------------------------------------- A: sesión sin SessionEnd
paso "A: sesión sA sin SessionEnd; la barre la ociosidad al arrancar sB"
SA="$(nuevo_sid)"
MENSAJE_A="Arreglé el parser de fechas porque truncaba el año."
hook claude SessionStart session-start.json "$SA"
echo dos >"$REPO/src/a.txt"
hook claude PostToolUse post-tool-use-edit.json "$SA"
git -C "$REPO" add src/a.txt
git -C "$REPO" commit -q -m "fix: el parser de fechas conserva el año"
hook claude Stop stop.json "$SA" "$MENSAJE_A"
sleep 2
SB="$(nuevo_sid)"
hook claude SessionStart session-start.json "$SB"
if espera 15 tiene_cabecera "$SA"; then
  [ "$(grep -c "^## .*sesión ${SA:0:8} " "$BANDEJA")" = 1 ] || fallo "A: la cabecera de sA no es única"
  grep -qF "fix: el parser de fechas conserva el año" "$BANDEJA" || fallo "A: falta el asunto del commit"
  grep -qF "$MENSAJE_A" "$BANDEJA" || fallo "A: falta el texto de cierre"
  espera 15 kb_limpia || fallo "A: la KB queda con cambios sin commitear: $(git -C "$KB" status --porcelain)"
  git -C "$KB" log --oneline -- log/sesiones-ana.md | grep -q . || fallo "A: no hay commit de captura de la bandeja"
else
  fallo "A: en 15 s no apareció la entrada de sA en log/sesiones-ana.md"
fi

# ---------------------------------------------------------------- B: SessionEnd limpio
paso "B: sesión sC con SessionEnd"
SC="$(nuevo_sid)"
hook claude SessionStart session-start.json "$SC"
hook claude PostToolUse post-tool-use-edit.json "$SC"
hook claude Stop stop.json "$SC" "Añadí el caso límite del año bisiesto."
hook claude SessionEnd session-end.json "$SC"
espera 15 tiene_cabecera "$SC" || fallo "B: en 15 s no apareció la entrada de sC"
espera 15 kb_limpia || fallo "B: la KB queda con cambios sin commitear antes de C"

# ---------------------------------------------------------------- C: documentación a mano
paso "C: sesión sD documenta a mano con exo write append"
SD="$(nuevo_sid)"
printf '## 2026-12-17 — nota manual de sD\nDecidí X porque Y.\n' >"$T/nota.md"
hook claude SessionStart session-start.json "$SD"
hook claude PostToolUse post-tool-use-edit.json "$SD"
exo write append --kb "$KB" --from "$T/nota.md" --create kbprueba/log/manual-bitacora >"$T/append.log" 2>&1 \
  || { cat "$T/append.log" >&2; fallo "C: exo write append --create falló"; }
hook claude PostToolUse post-tool-use-bash-write.json "$SD"
git -C "$KB" add log/manual-bitacora.md
git -C "$KB" commit -q -m "kb: bitácora manual de sD" >"$T/commit-c.log" 2>&1 \
  || { cat "$T/commit-c.log" >&2; fallo "C: el commit manual no pasó el pre-commit"; }
hook claude Stop stop.json "$SD" "Documenté la decisión a mano."
hook claude SessionEnd session-end.json "$SD"
espera 15 hay_asiento "$SD" || fallo "C: en 15 s no hay asiento de sD en el libro"
tiene_cabecera "$SD" && fallo "C: sD documentó a mano y aun así hay entrada automática"

# ---------------------------------------------------------------- D: solo lectura
paso "D: sesión sE solo con Read"
SE="$(nuevo_sid)"
hook claude SessionStart session-start.json "$SE"
hook claude PostToolUse post-tool-use-read.json "$SE"
hook claude Stop stop.json "$SE" "Leí el fichero y no toqué nada."
hook claude SessionEnd session-end.json "$SE"
espera 15 hay_asiento "$SE" || fallo "D: en 15 s no hay asiento de sE en el libro"
tiene_cabecera "$SE" && fallo "D: sE solo leyó y aun así hay entrada"

# ---------------------------------------------------------------- E: tasa
paso "E: exo captura tasa"
TASA="$(exo captura tasa --json)" || fallo "E: exo captura tasa falló"
for par in sesiones_con_trabajo=3 con_memoria=3 auto=2 manual=1; do
  campo="${par%=*}"; esperado="${par#*=}"
  real="$(jq -r ".data.$campo" <<<"$TASA")"
  [ "$real" = "$esperado" ] || fallo "E: $campo=$real, esperado $esperado"
done

# ---------------------------------------------------------------- F: ningún hook falló
paso "F: salidas de los hooks"
n_hooks="$(wc -l <"$RC_HOOKS")"
malos="$(grep -vc '^0 ' "$RC_HOOKS")"
[ "$malos" = 0 ] || fallo "F: $malos de $n_hooks hooks no salieron con 0: $(grep -v '^0 ' "$RC_HOOKS" | head -3)"

if [ "$fallos" -ne 0 ]; then
  echo "--- bandeja:" >&2; cat "$BANDEJA" >&2 2>/dev/null
  echo "--- libro:" >&2; cat "$LIBRO" >&2 2>/dev/null
  echo "--- stderr de hooks:" >&2; tail -5 "$T/hook-err.log" >&2
  echo "MEMAUTO E2E FALLO ($fallos)"
  exit 1
fi
echo "MEMAUTO E2E OK"
