#!/usr/bin/env bash
# Instalador de exo desde GitHub Releases.
#
# Deja el binario en $EXO_DIR (default ~/.local/bin), que normalmente está
# en el PATH: el pre-commit de la KB (plugins/exo/scripts/kb-precommit.sh:20-21)
# lo resuelve por `command -v exo` — mismo orden que los hooks — y solo si
# eso falla mira el literal $HOME/.local/bin/exo(.exe) como fallback. Si
# ninguno de los dos resuelve un exo ejecutable, ese gate sale 1 y BLOQUEA
# el commit (fail-closed, campaña H); el escape consciente es
# `git commit --no-verify`. Instalar exo en cualquier otro punto del PATH
# también deja el gate operativo.
set -euo pipefail

REPO="${EXO_REPO:-pguerrerolinares/exo}"
EXO_DIR="${EXO_DIR:-$HOME/.local/bin}"
VERSION="${EXO_VERSION:-latest}"

necesito() {
  command -v "$1" >/dev/null 2>&1 || { echo "install: falta '$1' en el PATH" >&2; exit 1; }
}
necesito curl
necesito uname

case "$(uname -s)" in
  Linux)
    # Guard de arquitectura: la release solo publica x86_64 para Linux. Sin él, en un ARM el checksum
    # CUADRA —el fichero baja entero, solo que es de otra arquitectura—, el
    # binario se copia encima de `~/.local/bin/exo` y el fallo llega tarde y
    # mal, como un «Exec format error» del `--version`.
    case "$(uname -m)" in
      x86_64|amd64) target=x86_64-unknown-linux-gnu; bin=exo ;;
      *) echo "install: no hay binario publicado para Linux $(uname -m); compila desde fuente (docs/instalacion.md)" >&2; exit 1 ;;
    esac ;;
  Darwin)
    echo "install: no hay binario publicado para macOS; compila desde fuente (docs/instalacion.md)" >&2; exit 1 ;;
  MINGW*|MSYS*|CYGWIN*)
    target=x86_64-pc-windows-msvc; bin=exo.exe ;;
  *)
    echo "install: plataforma no soportada: $(uname -s)" >&2; exit 1 ;;
esac

asset="exo-$target"
case "$bin" in *.exe) asset="$asset.exe";; esac

# Un script en el destino es el wrapper de una build con `cuda`
# (docs/instalacion.md §3). Copiar la release encima deja la máquina indexando
# en CPU sin que nada lo diga: pasó el 2026-10-21. Se comprueba antes de bajar
# nada; EXO_FORCE=1 es el escape consciente.
if [ -f "$EXO_DIR/$bin" ] && [ "$(head -c 2 "$EXO_DIR/$bin")" = '#!' ] && [ "${EXO_FORCE:-}" != 1 ]; then
  echo "install: $EXO_DIR/$bin es un wrapper (build con cuda), no un binario de release." >&2
  echo "install: para actualizarlo recompila el tag con --features cuda (docs/instalacion.md §3)." >&2
  echo "install: para reemplazarlo igualmente por la release (solo CPU): EXO_FORCE=1" >&2
  exit 1
fi

# EXO_BASE_URL es un seam de test declarado (scripts/test-install.sh sirve una
# release falsa por file://). En uso normal no se pone.
if [ -n "${EXO_BASE_URL:-}" ]; then
  base="$EXO_BASE_URL"
elif [ "$VERSION" = latest ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "install: bajando $asset de $base"
curl -fsSL "$base/$asset"        -o "$tmp/$asset"
curl -fsSL "$base/$asset.sha256" -o "$tmp/$asset.sha256"

# El checksum se verifica SIEMPRE y sin `|| true`: un binario a medias que se
# ejecuta es peor que uno que no se instala. Y se verifica ANTES de copiar, no
# después, para que un fallo no deje nada en el destino.
if command -v shasum >/dev/null 2>&1; then
  ( cd "$tmp" && shasum -a 256 -c "$asset.sha256" )
elif command -v sha256sum >/dev/null 2>&1; then
  ( cd "$tmp" && sha256sum -c "$asset.sha256" )
else
  echo "install: ni shasum ni sha256sum — no puedo verificar el binario" >&2
  exit 1
fi

# Igual que el checksum: el binario se prueba ANTES de reemplazar. Un asset
# que no arranca en esta máquina (p. ej. `GLIBC_2.43 not found`, #274) no
# puede pisar el exo que ya funcionaba: los hooks y el gate de la KB dependen
# de él. Se prueba desde $EXO_DIR (no desde mktemp: un /tmp `noexec` lo haría
# fallar por el sitio, no por el binario). El nombre acaba como $bin para
# que en Windows siga siendo un `.exe`. Se coloca con `cp`, no `mv`: si el
# destino es un symlink, se actualiza su destino como antes.
mkdir -p "$EXO_DIR"
nuevo="$EXO_DIR/.nuevo-$bin"
cp "$tmp/$asset" "$nuevo"
chmod 0755 "$nuevo"
if ! "$nuevo" --version >"$tmp/version.log" 2>&1; then
  rm -f "$nuevo"
  echo "install: el binario descargado no arranca en esta máquina; $EXO_DIR/$bin no se toca:" >&2
  cat "$tmp/version.log" >&2
  exit 1
fi
cp "$nuevo" "$EXO_DIR/$bin"
rm -f "$nuevo"
chmod 0755 "$EXO_DIR/$bin"
echo "install: instalado en $EXO_DIR/$bin"

case ":$PATH:" in
  *":$EXO_DIR:"*) ;;
  *) echo "install: AVISO — $EXO_DIR no está en tu PATH; añádelo a tu perfil" >&2 ;;
esac

"$EXO_DIR/$bin" --version

# `exo init` necesita --kb y --name, que un instalador no puede inventarse. Se
# encadena SOLO si el usuario los ha dado por entorno; si no, se imprime el
# comando. Divergencia declarada respecto a la spec de G5 ("encadena exo
# init"): inventar una KB por defecto sería peor que pedirla.
cfg="${EXO_CONFIG:-$HOME/.exo/config.toml}"
if [ -f "$cfg" ]; then
  echo "install: config ya existente en $cfg — no se toca"
elif [ -n "${EXO_INIT_KB:-}" ] && [ -n "${EXO_INIT_NAME:-}" ]; then
  "$EXO_DIR/$bin" init --kb "$EXO_INIT_KB" --name "$EXO_INIT_NAME"
else
  echo "install: no hay config en $cfg. Créala con:"
  echo "  $EXO_DIR/$bin init --kb <ruta-de-tu-kb> --name <nombre>"
fi

# Codex: si está instalado, registra los roles exo-consultor/exo-executor. Mismo
# patrón que doctor: un fallo avisa y la instalación sigue (spec exo-hook-codex §4.9).
if command -v codex >/dev/null 2>&1; then
  ec=0
  "$EXO_DIR/$bin" setup codex || ec=$?
  if [ "$ec" -ne 0 ]; then
    echo "install: setup codex falló (exit $ec): corre \`exo setup codex\`" >&2
  fi
fi

# doctor cierra la instalación diciendo qué falta en ESTA máquina. No hace
# fallar al instalador: su exit 3 significa "la máquina tiene deuda", no "la
# instalación falló". El informe se imprime entero, que es el punto.
# El exit 3 de doctor significa «esta máquina tiene deuda», no «la instalación
# falló», así que no se propaga — pero tampoco se traga en silencio:
# install.ps1 lo dice, y este no puede ser el más callado de los dos.
# `ec=$?` dentro de `if ! cmd` lee el de la negación (siempre 0): se captura
# fuera del `if`. `|| ec=$?` además lo saca del alcance de `set -e`.
ec=0
"$EXO_DIR/$bin" doctor || ec=$?
if [ "$ec" -ne 0 ]; then
  echo "install: doctor ha marcado deuda (exit $ec) — mira las filas 'fail' de arriba" >&2
fi
