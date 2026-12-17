#!/usr/bin/env bash
# Materializa un caso del eval: copia del repo en el commit base con el diff
# aplicado, brief, diff y el prompt del reviewer generado desde el skill tal
# como está ahora. No lanza ningún modelo: imprime la ruta del prompt.
#
# Uso: evals/libre-reviewer/preparar.sh <caso> <destino>
set -euo pipefail

aqui="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
raiz="$(git -C "$aqui" rev-parse --show-toplevel)"
caso="${1:?uso: preparar.sh <caso> <destino>}"
dest="${2:?uso: preparar.sh <caso> <destino>}"
dir_caso="$aqui/casos/$caso"
agentes="$raiz/plugins/exo/skills/fabrica/agentes.md"

if [ ! -d "$dir_caso" ]; then
  hay=""
  for d in "$aqui"/casos/*/; do hay="$hay $(basename "$d")"; done
  echo "preparar: no existe el caso '$caso' (hay:$hay)" >&2
  exit 2
fi
[ ! -e "$dest" ] || { echo "preparar: '$dest' ya existe; cada corrida va en un directorio nuevo" >&2; exit 2; }
base="$(cat "$aqui/base.txt")"
git -C "$raiz" cat-file -e "$base^{commit}" 2>/dev/null || { echo "preparar: el commit base $base no está en este clon" >&2; exit 2; }

mkdir -p "$dest/repo"
dest="$(cd "$dest" && pwd)"
git -C "$raiz" archive "$base" | tar -x -C "$dest/repo"
# `git apply` fuera de un repo: el directorio destino no tiene .git.
(cd "$dest/repo" && git apply --unsafe-paths --directory="$dest/repo" "$dir_caso/diff.patch" 2>/dev/null) ||
  (cd "$dest/repo" && patch -p1 -s < "$dir_caso/diff.patch")
cp "$dir_caso/brief.md" "$dir_caso/diff.patch" "$dest/"

python3 - "$agentes" "$dest" <<'PY'
import re, sys
agentes, dest = sys.argv[1], sys.argv[2]
texto = open(agentes, encoding="utf-8").read()

def bloque(desde):
    seccion = texto[texto.index(desde):]
    m = re.search(r"```\n(.*?)```", seccion, re.S)
    if not m:
        sys.exit(f"preparar: no encuentro el bloque tras «{desde}» en {agentes}")
    return m.group(1).strip()

limites = bloque("`[LÍMITES]` en todos")
prompt = bloque("## Reviewer del carril pequeño")
entorno = (
    f"\n\nNotas del entorno: tu copia del repo no tiene .git y es tuya (puedes "
    f"compilar y ejecutar en ella). Trabaja solo dentro de `{dest}` y no leas "
    f"nada fuera de esa carpeta. Tu directorio temporal va dentro de `{dest}/tmp`."
)
for hueco, valor in {
    "[BRIEF_FILE]": f"{dest}/brief.md",
    "[DIFF_FILE]": f"{dest}/diff.patch",
    "[RUTA ABSOLUTA DEL WORKTREE]": f"{dest}/repo",
    "[LÍMITES]": limites + entorno,
    "[REVIEW_FILE]": f"{dest}/review.md",
}.items():
    if hueco not in prompt:
        sys.exit(f"preparar: el prompt del skill ya no tiene el hueco {hueco}")
    prompt = prompt.replace(hueco, valor)
open(f"{dest}/prompt.md", "w", encoding="utf-8").write(prompt + "\n")
PY
echo "$dest/prompt.md"
