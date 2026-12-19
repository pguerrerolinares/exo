#!/usr/bin/env bash
# Lint del bash de hooks: dos reglas duras del proyecto que un grep caza.
#
# P4 — `exit_code` no existe en el payload de PostToolUse:Bash. Un hook que lo
#      lee decide sobre un campo que siempre falta (fallos: PostToolUseFailure;
#      denegaciones: PermissionDenied). Rojo en cualquier mención de `exit_code`
#      fuera de un comentario.
# P6 — `cmd &` desde un hook sin redirigir stdin, stdout y stderr deja al
#      harness esperando al hijo o heredándole los handles. Rojo en una línea
#      que termina en `&` (no `&&`) sin `</dev/null` (o `<&-`) y sin redirigir
#      stdout y stderr (`>…`/`1>…` y `2>…`, o `&>…`/`>… 2>&1`).
#
# Excepción explícita: `# hooks-lint: permite <motivo>` en la misma línea.
# No mira los `test-*.sh`: son fixtures que corren en dev/CI, no hooks.
# Heurística de línea: no sigue continuaciones `\` ni funciones que redirigen
# por fuera.
# Uso: check-hooks-lint.sh [<dir>...]   (default plugins/exo/scripts engine/scripts)
set -uo pipefail
[ "$#" -gt 0 ] || set -- plugins/exo/scripts engine/scripts

FICHEROS=()
for d in "$@"; do
  [ -d "$d" ] || { echo "check-hooks-lint: no existe $d" >&2; exit 1; }
  mapfile -t -O "${#FICHEROS[@]}" FICHEROS < <(find "$d" -maxdepth 1 -type f -name '*.sh' ! -name 'test-*' | sort)
done
# Cero ficheros escaneados sería un verde sin haber mirado nada.
if [ "${#FICHEROS[@]}" -eq 0 ]; then
  echo "check-hooks-lint: ningún .sh que mirar en $*" >&2
  exit 1
fi

awk '
  function sin_comentario(l,   i, c, q) {
    # Corta en el primer `#` que abre comentario (inicio o tras espacio, fuera de comillas).
    q = ""
    for (i = 1; i <= length(l); i++) {
      c = substr(l, i, 1)
      if (q != "") { if (c == q) q = ""; continue }
      if (c == "\"" || c == "\x27") { q = c; continue }
      if (c == "#" && (i == 1 || substr(l, i - 1, 1) ~ /[[:space:]]/)) return substr(l, 1, i - 1)
    }
    return l
  }
  /# hooks-lint: permite [^[:space:]]/ { next }
  {
    l = sin_comentario($0)
    if (l ~ /exit_code/) {
      printf "%s:%d: P4 exit_code no existe en PostToolUse:Bash (usa PostToolUseFailure/PermissionDenied): %s\n", FILENAME, FNR, substr($0, 1, 100)
      malas++
    }
    t = l; sub(/[[:space:]]+$/, "", t)
    if (t ~ /[^&]&$/ && t !~ /[<>|]&$/) {
      cuerpo = substr(t, 1, length(t) - 1)
      stdin_ok  = (cuerpo ~ /<[[:space:]]*\/dev\/null/ || cuerpo ~ /<&-/)
      ambos     = (cuerpo ~ /&>/)
      stdout_ok = ambos || (cuerpo ~ /(^|[^0-9&<>2])1?>[>]?[[:space:]]*[^&[:space:]]/)
      stderr_ok = ambos || (cuerpo ~ /2>[>]?[[:space:]]*[^[:space:]]/)
      if (!(stdin_ok && stdout_ok && stderr_ok)) {
        printf "%s:%d: P6 `cmd &` sin redirigir stdin, stdout y stderr (o \"async\": true): %s\n", FILENAME, FNR, substr($0, 1, 100)
        malas++
      }
    }
  }
  END { exit malas > 0 }
' "${FICHEROS[@]}"
