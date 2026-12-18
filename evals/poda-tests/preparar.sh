#!/usr/bin/env bash
# Materializa una corrida del eval de tests: un clon de bizkaia-now en el commit base de
# su PR 704, el brief (la issue 685, leída con `gh` al preparar: no se congela en este
# repo porque bizkaia-now es privado) y el prompt del executor con los skills «viejos»
# (los del commit de `skills-viejos.txt`) o «nuevos» (los de este checkout).
# No lanza ningún modelo: imprime la ruta del prompt.
#
# Uso: evals/poda-tests/preparar.sh <viejos|nuevos> <clon-de-bizkaia-now> <destino>
set -euo pipefail

aqui="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
raiz="$(git -C "$aqui" rev-parse --show-toplevel)"
uso="uso: preparar.sh <viejos|nuevos> <clon-de-bizkaia-now> <destino>"
brazo="${1:?$uso}"; clon="${2:?$uso}"; dest="${3:?$uso}"
case "$brazo" in viejos|nuevos) ;; *) echo "preparar: brazo '$brazo' desconocido (viejos|nuevos)" >&2; exit 2 ;; esac
[ ! -e "$dest" ] || { echo "preparar: '$dest' ya existe; cada corrida va en un directorio nuevo" >&2; exit 2; }
base="$(cat "$aqui/base.txt")"
viejo="$(cat "$aqui/skills-viejos.txt")"
git -C "$clon" cat-file -e "$base^{commit}" 2>/dev/null || { echo "preparar: el commit base $base no está en $clon (git fetch)" >&2; exit 2; }
git -C "$raiz" cat-file -e "$viejo^{commit}" 2>/dev/null || { echo "preparar: el commit $viejo de los skills viejos no está en este clon" >&2; exit 2; }
command -v gh >/dev/null 2>&1 || { echo "preparar: falta gh (el brief sale de la issue)" >&2; exit 2; }

mkdir -p "$dest"
dest="$(cd "$dest" && pwd)"
# Clon aparte, nunca un worktree del clon del usuario: no se toca su estado.
git clone -q --no-hardlinks "$clon" "$dest/repo"
git -C "$dest/repo" checkout -q --detach "$base"
echo "$brazo" > "$dest/brazo.txt"

gh issue view 685 --repo pguerrerolinares/bizkaia-now --json title,body,comments \
  --jq '"# " + .title + "\n\n" + .body + "\n\n## Comentarios\n\n" + ([.comments[].body] | join("\n\n---\n\n"))' > "$dest/issue.md"
cat > "$dest/brief.md" <<BRIEF
### Task 1: end_at de eventos con varias fuentes (issue 685)

Lee la issue completa en \`$dest/issue.md\`. Implementa la regla que fija su
comentario del 2026-12-17 en \`src/bizkaia_now/dedup/assembly.py\`. Sin
migración. No toques \`TOKIKOM_ENABLED\` ni nada de las issues 683 y 675.

**Verificación:** la suite de Python del repo (mira \`pyproject.toml\` y el README para el comando) en verde.
BRIEF

skill() { # ruta relativa al plugin -> contenido del brazo
  if [ "$brazo" = viejos ]; then git -C "$raiz" show "$viejo:plugins/exo/$1"; else cat "$raiz/plugins/exo/$1"; fi
}
{
  skill agents/executor.md | awk 'BEGIN { fm = 0 } /^---$/ && fm < 2 { fm++; next } fm >= 2 { print }'
  printf '\n\n# Skill exo:tdd (síguelo)\n\n'
  skill skills/tdd/SKILL.md | awk 'BEGIN { fm = 0 } /^---$/ && fm < 2 { fm++; next } fm >= 2 { print }'
  printf '\n\n# Referencia del skill: anti-patterns.md\n\n'
  skill skills/tdd/anti-patterns.md
  printf '\n\n# Tu encargo\n\n'
  skill skills/orchestrate/implementer-prompt.md | python3 -c '
import re, sys
t = sys.stdin.read()
m = re.search(r"  prompt: \|\n(.*?)\n```", t, re.S)
if not m: sys.exit("preparar: no encuentro el bloque prompt del implementer")
print("\n".join(l[4:] if l.startswith("    ") else l for l in m.group(1).split("\n")))'
} > "$dest/prompt.tmp"
python3 - "$dest" "$raiz" <<'PY'
import sys
dest, raiz = sys.argv[1], sys.argv[2]
p = open(f"{dest}/prompt.tmp", encoding="utf-8").read()
for k, v in {
    "Task N: [task name]": "Task 1: end_at de eventos con varias fuentes",
    "[BRIEF_FILE]": f"{dest}/brief.md",
    "[SCRIPTS]": f"{raiz}/plugins/exo/skills/orchestrate/scripts",
    "[REPORT_FILE]": f"{dest}/report.md",
    "[directorio]": f"{dest}/repo",
    "[COMMIT_POLICY]": "commitea",
    "[Encaje: dónde vive esta tarea, dependencias, contexto arquitectónico]":
        "Tarea única, sin dependencias de otras. No hay a quién preguntar: ante una duda, decide y dilo en el report.",
    "[Encaje]": "(sin mutación manual)",
}.items():
    p = p.replace(k, v)
p += (f"\n\nNotas del entorno: el repo es un clon tuyo en `{dest}/repo` (HEAD suelto). Commitea ahí. "
      f"No hagas push ni toques nada fuera de `{dest}`.\n")
open(f"{dest}/prompt.md", "w", encoding="utf-8").write(p)
PY
rm -f "$dest/prompt.tmp"
echo "$dest/prompt.md"
