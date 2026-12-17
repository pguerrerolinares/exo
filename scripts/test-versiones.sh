#!/usr/bin/env bash
# Gate: los números de versión publicados no se contradicen entre sí.
#
# exo publica DOS artefactos con ciclo propio (decisión D3 de la campaña B):
#   - el engine: `engine/Cargo.toml` [package] version == tag de release `vX.Y.Z`
#     (lo que imprime `exo --version`);
#   - el plugin: `plugins/exo/.claude-plugin/plugin.json` .version ==
#     `.claude-plugin/marketplace.json` .plugins[0].version (lo que Claude Code
#     usa para detectar actualizaciones).
# Sin gate, el mismo número vivía en dos ficheros a mano y la metadata del
# marketplace llegó a decir 1.0.0 con el plugin en 1.1.2.
#
# Uso: scripts/test-versiones.sh            # coherencia del árbol
#      scripts/test-versiones.sh v0.2.0     # además, el tag casa con Cargo.toml
set -euo pipefail
# Campaña L Task 4 (docs/backlog.md, ítem "El cd sin guarda contra una
# sustitución vacía sigue en tres gates de CI", mismo fix que 960a319): `cd
# "$(git rev-parse --show-toplevel)"` directo tiene un fallo silencioso — si
# la sustitución sale vacía, `cd ""` devuelve 0 sin moverse y bajo
# `set -e` eso NO aborta. Captura la raíz, la comprueba y entonces se mueve.
RAIZ="$(git rev-parse --show-toplevel)" || exit 1
if [ -z "$RAIZ" ]; then
  echo "test-versiones: git rev-parse --show-toplevel no devolvió nada" >&2
  exit 1
fi
cd "$RAIZ" || exit 1

fallos=0
plugin="$(jq -r '.version // empty' plugins/exo/.claude-plugin/plugin.json)"
market="$(jq -r '.plugins[] | select(.name == "exo") | .version // empty' .claude-plugin/marketplace.json)"
engine="$(sed -n 's/^version = "\(.*\)"$/\1/p' engine/Cargo.toml | head -n 1)"

if [ -z "$plugin" ] || [ "$plugin" != "$market" ]; then
  echo "[FAIL] plugin.json dice '$plugin' y marketplace.json dice '$market'" >&2
  fallos=1
fi
if jq -e '.metadata.version' .claude-plugin/marketplace.json >/dev/null; then
  echo "[FAIL] marketplace.json lleva metadata.version: un tercer número sin dueño. Quítalo." >&2
  fallos=1
fi
if [ -z "$engine" ]; then
  echo "[FAIL] no leo la versión de engine/Cargo.toml" >&2
  fallos=1
fi
if [ "$#" -ge 1 ] && [ "$1" != "v$engine" ]; then
  echo "[FAIL] el tag '$1' no casa con engine/Cargo.toml ($engine): el binario diría otra versión" >&2
  fallos=1
fi

# ENGINE_MIN (campaña H): el mínimo de engine que el plugin instalado declara
# necesitar (lo lee `exo doctor` del plugin en caché, y el hook
# `exo hook <h> SessionStart --min` del propio binario en ejecución). Tiene
# que ser <= la versión real de engine — un
# ENGINE_MIN por delante de lo que el propio repo publica marcaría todo
# binario recién compilado como "viejo".
engine_min="$(tr -d '[:space:]' < plugins/exo/ENGINE_MIN 2>/dev/null || true)"
if [ -z "$engine_min" ]; then
  echo "[FAIL] no leo plugins/exo/ENGINE_MIN" >&2
  fallos=1
elif [ -n "$engine" ]; then
  . plugins/exo/scripts/_engine-version.sh
  if semver_lt "$engine" "$engine_min"; then
    echo "[FAIL] ENGINE_MIN ($engine_min) es MAYOR que engine/Cargo.toml ($engine): todo binario recién compilado se reportaría como viejo" >&2
    fallos=1
  fi
fi

# ENGINE_MIN 0.19.0 (plugin 1.37.1): kb-precommit.sh llama `exo secrets --staged`
# y el skill document cuenta con el gate de secretos de `exo write`; un engine
# < 0.19 no conoce `secrets` (clap, rc=2) y deja el gate apagado. Antes, 0.18.0
# (plugin 1.36.0): hooks.json llama `exo hook claude
# UserPromptSubmit` y el arranque lee `[uso]` (mapa, compromiso, bloqueo), que
# un engine < 0.18 ignora o no conoce. Antes, 0.15.0 (plugin 1.33.0): B mueve el estado al engine, y hooks.json
# pasa a necesitar `exo hook claude SessionStart --min` y `exo hook claude Stop`
# (los scripts exo-recall.sh/exo-index.sh se borran; spec exo-hook-codex §5.7).
# A diferencia de las reglas (#184, 0.10.0, que los consumidores toleran
# ausentes), un `exo` más viejo deja SessionStart/Stop sin efecto; ENGINE_MIN lo
# avisa en SessionStart. Se sube solo con un cambio que lo exija de verdad.
if [ "$engine_min" != "0.19.0" ]; then
  echo "[FAIL] ENGINE_MIN es '$engine_min', esperado 0.19.0: subirlo deja en engine-stale a los engines anteriores; si el cambio lo exige de verdad, actualiza esta guardia con el porqué" >&2
  fallos=1
fi

# Tres manifests del plugin con la misma versión (Claude, marketplace, Codex).
codex_plugin="$(jq -r '.version // empty' plugins/exo/.codex-plugin/plugin.json)"
if [ -z "$codex_plugin" ] || [ "$codex_plugin" != "$plugin" ]; then
  echo "[FAIL] .codex-plugin/plugin.json dice '$codex_plugin' y .claude-plugin/plugin.json dice '$plugin'" >&2
  fallos=1
fi

# Los --min de los hooks (Claude y Codex) son ENGINE_MIN: si no, el aviso
# engine-stale y el fichero ENGINE_MIN discrepan.
for f in plugins/exo/hooks/hooks.json plugins/exo/hooks/codex.json; do
  mins="$(grep -oE -e '--min [0-9]+\.[0-9]+\.[0-9]+' "$f" | awk '{print $2}' | sort -u)"
  if [ -z "$mins" ]; then
    echo "[FAIL] $f no lleva ningún --min" >&2
    fallos=1
  elif [ "$mins" != "$engine_min" ]; then
    echo "[FAIL] $f: --min '$(printf '%s' "$mins" | tr '\n' ' ')' no es ENGINE_MIN ($engine_min)" >&2
    fallos=1
  fi
done

# El CLI de claude que valida el mod está pineado en dos workflows: tienen que
# coincidir o CI y release validarían contra versiones distintas.
claude_ci="$(sed -nE 's/^[[:space:]]*CLAUDE_CODE_VERSION:[[:space:]]*([^[:space:]#]+).*/\1/p' .github/workflows/ci.yml)"
claude_rel="$(sed -nE 's/^[[:space:]]*CLAUDE_CODE_VERSION:[[:space:]]*([^[:space:]#]+).*/\1/p' .github/workflows/release.yml)"
if [ -z "$claude_ci" ] || [ "$claude_ci" != "$claude_rel" ]; then
  echo "[FAIL] CLAUDE_CODE_VERSION difiere entre ci.yml ('$claude_ci') y release.yml ('$claude_rel')" >&2
  fallos=1
fi

[ "$fallos" -eq 0 ] && echo "[OK] engine $engine · plugin $plugin · ENGINE_MIN $engine_min"
exit "$fallos"
