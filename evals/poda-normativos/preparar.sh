#!/usr/bin/env bash
# Materializa el caso: un repo git con base y head, el review-package generado con el
# `review-package` de este checkout, y el prompt del reviewer sacado de
# `reviewer-prompt.md` tal como está ahora. No lanza ningún modelo.
#
# Uso: evals/poda-normativos/preparar.sh <con|sin> <destino> [caso]
#   caso: `caso` (por defecto, 30 líneas) o `caso-grande` (los mismos normativos
#         enterrados en un diff de más de 1.000 líneas).
#   con: el package lleva la sección `## NORMATIVOS`.
#   sin: mismo package y mismo prompt, sin esa sección (el reviewer tiene que
#        encontrar las líneas normativas él solo).
set -euo pipefail

aqui="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
raiz="$(git -C "$aqui" rev-parse --show-toplevel)"
brazo="${1:?uso: preparar.sh <con|sin> <destino>}"
dest="${2:?uso: preparar.sh <con|sin> <destino>}"
caso="${3:-caso}"
[ -d "$aqui/$caso/base" ] || { echo "preparar: caso '$caso' desconocido (caso|caso-grande)" >&2; exit 2; }
case "$brazo" in con|sin) ;; *) echo "preparar: brazo '$brazo' desconocido (con|sin)" >&2; exit 2 ;; esac
[ ! -e "$dest" ] || { echo "preparar: '$dest' ya existe; cada corrida va en un directorio nuevo" >&2; exit 2; }

mkdir -p "$dest/repo"
dest="$(cd "$dest" && pwd)"
g() { git -C "$dest/repo" -c user.email=eval@local -c user.name=eval "$@"; }
g init -q
cp -R "$aqui/$caso/base/." "$dest/repo/"
g add . >/dev/null; g commit -qm base
rm -rf "$dest/repo/src" "$dest/repo/tests"
cp -R "$aqui/$caso/head/." "$dest/repo/"
g add . >/dev/null; g commit -qm "feat: descuentos de campaña"
cp "$aqui/$caso/brief.md" "$aqui/$caso/report.md" "$dest/"
: > "$dest/plan.md"

# Sin mutación: mide la adjudicación, no el score (y mutmut puede no estar).
(cd "$dest/repo" && EXO_MUTATION=0 "$raiz/plugins/exo/skills/orchestrate/scripts/review-package" \
  "$dest/plan.md" HEAD~1 HEAD "$dest/package.diff" >/dev/null)
if [ "$brazo" = sin ]; then
  awk '/^## NORMATIVOS$/ { exit } { print }' "$dest/package.diff" > "$dest/package.tmp" && mv "$dest/package.tmp" "$dest/package.diff"
fi

python3 - "$raiz/plugins/exo/skills/orchestrate/reviewer-prompt.md" "$dest" <<'PY'
import re, sys
fuente, dest = sys.argv[1], sys.argv[2]
texto = open(fuente, encoding="utf-8").read()
m = re.search(r"  prompt: \|\n(.*?)\n```", texto, re.S)
if not m:
    sys.exit(f"preparar: no encuentro el bloque `prompt: |` en {fuente}")
prompt = "\n".join(l[4:] if l.startswith("    ") else l for l in m.group(1).split("\n"))
# El párrafo de re-review es opcional en el template: fuera.
prompt = re.sub(r"\[Solo en re-review acotada:.*?\]\n\n", "", prompt, flags=re.S)
for clave, valor in {
    "[BRIEF_FILE]": f"{dest}/brief.md",
    "[GLOBAL_CONSTRAINTS]": "(ninguna)",
    "[REPORT_FILE]": f"{dest}/report.md",
    "[BASE_SHA]": "HEAD~1",
    "[HEAD_SHA]": "HEAD",
    "[DIFF_FILE]": f"{dest}/package.diff",
    "[REVIEW_FILE]": f"{dest}/review.md",
}.items():
    prompt = prompt.replace(clave, valor)
prompt += (
    f"\n\nNotas del entorno: el repo está en `{dest}/repo`. Trabaja solo dentro de "
    f"`{dest}` y no leas nada fuera de ese directorio.\n"
)
open(f"{dest}/prompt.md", "w", encoding="utf-8").write(prompt)
PY
echo "$dest/prompt.md"
