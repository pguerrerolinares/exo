#!/usr/bin/env bash
# Gate de install.sh, sin red: se fabrica una "release" en un directorio local
# y se sirve por file://, que curl sabe leer.
#
# El caso que importa es el segundo: un checksum que no cuadra tiene que
# ABORTAR y NO dejar binario instalado. Un instalador que verifica el hash y
# sigue igual es peor que uno que no lo verifica, porque parece seguro.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
fallos=0

case "$(uname -s)" in
  Linux)  asset="exo-x86_64-unknown-linux-gnu"; bin="exo" ;;
  MINGW*|MSYS*|CYGWIN*) asset="exo-x86_64-pc-windows-msvc.exe"; bin="exo.exe" ;;
  *) echo "test-install: plataforma no soportada por el test: $(uname -s)" >&2; exit 1 ;;
esac

fabrica_release() {
  local dir="$1" contenido="$2"
  mkdir -p "$dir"
  printf '%s' "$contenido" > "$dir/$asset"
  # Mismo fallback que install.sh: si el test exigiera `shasum` donde el
  # instalador funciona con `sha256sum`, no podria correr en maquinas que el
  # producto si soporta.
  if command -v shasum >/dev/null 2>&1; then
    ( cd "$dir" && shasum -a 256 "$asset" > "$asset.sha256" )
  else
    ( cd "$dir" && sha256sum "$asset" > "$asset.sha256" )
  fi
}

# file_url: construye un file:// que el curl instalado sepa abrir. En
# Linux/macOS, $dir (POSIX) tal cual basta. En Git Bash el curl empaquetado es
# el build nativo de mingw-w64 (no enlaza contra el runtime msys), así que NO
# traduce rutas POSIX por su cuenta: un file:///tmp/... que mktemp produce le
# resulta ilegible aunque el fichero exista. cygpath -m da la ruta con letra de
# unidad que ese curl sí entiende; donde no hay cygpath (Linux/macOS) esta
# rama no se toca.
file_url() {
  local dir="$1"
  if command -v cygpath >/dev/null 2>&1; then
    printf 'file://%s' "$(cygpath -m "$dir")"
  else
    printf 'file://%s' "$dir"
  fi
}

# --- Caso 1: checksum correcto -> instala y el binario queda donde el gate mira
rel="$TMP/release-ok"; dest="$TMP/bin-ok"
fabrica_release "$rel" '#!/bin/sh
echo exo-falso'
if EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/ok.log" 2>&1; then
  if [ -x "$dest/$bin" ]; then
    echo "test-install: OK — instalado en $dest/$bin"
  else
    echo "test-install: FALLO — salió 0 pero no hay binario en $dest/$bin" >&2
    fallos=1
  fi
else
  echo "test-install: FALLO — el caso bueno no instaló (exit $?)" >&2
  cat "$TMP/ok.log" >&2
  fallos=1
fi

# --- Caso 2: checksum manipulado -> aborta y NO deja binario
rel="$TMP/release-mala"; dest="$TMP/bin-malo"
fabrica_release "$rel" '#!/bin/sh
echo exo-falso'
# Se corrompe el binario DESPUÉS de firmar: el .sha256 ya no cuadra.
printf 'basura' >> "$rel/$asset"
if EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/malo.log" 2>&1; then
  echo "test-install: FALLO — un checksum que no cuadra salió 0" >&2
  fallos=1
else
  if [ -e "$dest/$bin" ]; then
    echo "test-install: FALLO — abortó pero dejó el binario instalado" >&2
    fallos=1
  else
    echo "test-install: OK — checksum malo aborta y no instala nada"
  fi
fi

# --- Caso 3: el destino es un wrapper (build con `cuda`, docs/instalacion.md
# §3) -> aborta sin tocarlo; con EXO_FORCE=1 lo reemplaza. Pisarlo en
# silencio deja la máquina indexando en CPU sin que nada lo diga.
rel="$TMP/release-wrapper"; dest="$TMP/bin-wrapper"
fabrica_release "$rel" '#!/bin/sh
echo exo-falso'
mkdir -p "$dest"
# shellcheck disable=SC2016 # el wrapper es texto literal del fixture
wrapper='#!/bin/sh
exec "$HOME/.local/lib/exo/exo" "$@"'
printf '%s\n' "$wrapper" > "$dest/$bin"
if EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/wrapper.log" 2>&1; then
  echo "test-install: FALLO — pisó un wrapper sin EXO_FORCE y salió 0" >&2
  fallos=1
elif [ "$(cat "$dest/$bin")" != "$wrapper" ]; then
  echo "test-install: FALLO — abortó pero el wrapper cambió" >&2
  fallos=1
elif ! grep -q 'EXO_FORCE=1' "$TMP/wrapper.log"; then
  echo "test-install: FALLO — abortó sin decir cómo forzarlo" >&2
  cat "$TMP/wrapper.log" >&2
  fallos=1
else
  echo "test-install: OK — un wrapper en el destino aborta y queda intacto"
fi
if EXO_FORCE=1 EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/wrapper-force.log" 2>&1 \
   && grep -q 'exo-falso' "$dest/$bin"; then
  echo "test-install: OK — con EXO_FORCE=1 reemplaza el wrapper"
else
  echo "test-install: FALLO — EXO_FORCE=1 no reemplazó el wrapper" >&2
  cat "$TMP/wrapper-force.log" >&2
  fallos=1
fi

# --- Caso 4 (#231): doctor con deuda (exit 3) -> la instalación sale 0, pero
# el aviso nombra el exit real. `ec=$?` dentro de `if ! cmd` imprimía «exit 0».
rel="$TMP/release-deuda"; dest="$TMP/bin-deuda"
# shellcheck disable=SC2016 # el binario falso es texto literal del fixture
fabrica_release "$rel" '#!/bin/sh
[ "$1" = doctor ] && exit 3
echo exo-falso'
if ! EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/deuda.log" 2>&1; then
  echo "test-install: FALLO — la deuda de doctor tumbó la instalación" >&2
  cat "$TMP/deuda.log" >&2
  fallos=1
elif ! grep -q 'deuda (exit 3)' "$TMP/deuda.log"; then
  echo "test-install: FALLO — el aviso no nombra el exit 3 de doctor" >&2
  cat "$TMP/deuda.log" >&2
  fallos=1
else
  echo "test-install: OK — doctor con exit 3 avisa con su código y no aborta"
fi

# --- Caso 5: con `codex` en el PATH, `exo setup codex` que sale 3 -> la
# instalación sale 0 y el aviso nombra el exit y el comando para reintentar.
rel="$TMP/release-codex"; dest="$TMP/bin-codex"; fakebin="$TMP/path-codex"
# shellcheck disable=SC2016 # el binario falso es texto literal del fixture
fabrica_release "$rel" '#!/bin/sh
[ "$1" = setup ] && exit 3
echo exo-falso'
mkdir -p "$fakebin"
printf '#!/bin/sh\nexit 0\n' > "$fakebin/codex"
chmod +x "$fakebin/codex"
if ! PATH="$fakebin:$PATH" EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/codex.log" 2>&1; then
  echo "test-install: FALLO — setup codex con exit 3 tumbó la instalación" >&2
  cat "$TMP/codex.log" >&2
  fallos=1
elif ! grep -qF "setup codex falló (exit 3): corre \`exo setup codex\`" "$TMP/codex.log"; then
  echo "test-install: FALLO — el aviso no nombra el exit 3 ni el comando" >&2
  cat "$TMP/codex.log" >&2
  fallos=1
else
  echo "test-install: OK — setup codex con exit 3 avisa y no aborta"
fi

# --- Caso 6: sin `codex` en el PATH no se invoca `setup codex`.
rel="$TMP/release-sincodex"; dest="$TMP/bin-sincodex"; marca="$TMP/marca-setup"
fabrica_release "$rel" "#!/bin/sh
[ \"\$1\" = setup ] && : > '$marca'
echo exo-falso"
sinpath="$TMP/path-vacio"; mkdir -p "$sinpath"
for t in bash curl uname mktemp mkdir chmod mv rm cat sed grep tr dirname head awk shasum sha256sum cut sort install ln cp tee date; do
  p="$(command -v "$t" 2>/dev/null)" && [ -n "$p" ] && ln -sf "$p" "$sinpath/$t"
done
if PATH="$sinpath" EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" "$sinpath/bash" ./install.sh >"$TMP/sincodex.log" 2>&1 && [ ! -e "$marca" ]; then
  echo "test-install: OK — sin codex no se invoca setup codex"
else
  echo "test-install: FALLO — sin codex en el PATH se invocó setup codex o falló la instalación" >&2
  cat "$TMP/sincodex.log" >&2
  fallos=1
fi

# --- Caso 7 (estático; install.ps1 no corre fuera de Windows): tras la llamada
# nativa `setup codex` se mira $LASTEXITCODE, y no hay try/catch que lo esconda.
# shellcheck disable=SC2016 # `$` literales de PowerShell
if grep -A1 -F '& $destino setup codex' install.ps1 | tail -1 | grep -qF '$LASTEXITCODE -ne 0'; then
  echo "test-install: OK — install.ps1 mira \$LASTEXITCODE tras setup codex"
else
  echo "test-install: FALLO — install.ps1 no comprueba \$LASTEXITCODE justo tras setup codex" >&2
  fallos=1
fi

# --- Caso 8 (#274): el asset baja con checksum bueno pero no arranca en esta
# máquina (p. ej. GLIBC_2.43 not found) -> aborta y el binario previo sigue
# intacto. Antes se copiaba encima y luego se probaba --version.
rel="$TMP/release-noarranca"; dest="$TMP/bin-noarranca"
fabrica_release "$rel" '#!/bin/sh
echo "version GLIBC_2.43 not found" >&2
exit 1'
mkdir -p "$dest"
printf '#!/bin/sh\necho exo-bueno\n' > "$dest/$bin"
chmod 0755 "$dest/$bin"
# EXO_FORCE=1: el binario previo del fixture es un script y si no lo tomaría por wrapper.
if EXO_FORCE=1 EXO_BASE_URL="$(file_url "$rel")" EXO_DIR="$dest" bash ./install.sh >"$TMP/noarranca.log" 2>&1; then
  echo "test-install: FALLO — un binario que no arranca salió 0" >&2
  fallos=1
elif ! grep -q 'exo-bueno' "$dest/$bin"; then
  echo "test-install: FALLO — abortó pero pisó el binario previo" >&2
  fallos=1
elif [ -e "$dest/.nuevo-$bin" ]; then
  echo "test-install: FALLO — abortó pero dejó el binario de prueba en el destino" >&2
  fallos=1
elif ! grep -q 'GLIBC_2.43' "$TMP/noarranca.log"; then
  echo "test-install: FALLO — abortó sin enseñar el error del binario" >&2
  cat "$TMP/noarranca.log" >&2
  fallos=1
else
  echo "test-install: OK — un binario que no arranca aborta y deja el previo intacto"
fi

[ "$fallos" -eq 0 ] || { echo "test-install: hay fallos" >&2; exit 1; }
echo "test-install: OK — los ocho casos"
