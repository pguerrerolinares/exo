#!/usr/bin/env bash
# factory-dispatch.sh — de una issue de GitHub a un PR, sin nadie delante.
#
# Elige UNA issue, lanza `claude -p` con exo:factory en un clon desechable y, si
# lo que vuelve pasa las comprobaciones, sube la rama y abre el PR. Nunca mergea.
#
# Quién puede qué: el agente trabaja sin credenciales de GitHub y con el entorno
# vacío (solo la lista de `lanzar_agente`), porque hereda si no las API keys de
# la shell: con ANTHROPIC_API_KEY cobraría de la API y no de la suscripción.
# Las credenciales las usa solo este script, desde un repo que el agente no toca.
# NO es un sandbox: el agente corre con tu usuario y puede leer tu disco. Por eso
# solo entran issues escritas por el dueño del repo, y sin sus comentarios.
#
# Uso: scripts/factory-dispatch.sh <owner/repo> [--issue N] [--dry-run]
#   Sin --issue: la issue más antigua con la etiqueta factory:ready.
#   Con --issue: esa, sin exigir la etiqueta (lanzamiento a mano).
#
# El PR lleva al final la sección «Supresiones y tests quitados»: lo que el cambio
# apaga (lint, tipos, tests saltados o quitados), sacado del diff por
# factory-supresiones.sh. Informa, no bloquea.
#
# Etiquetas: factory:ready → factory:running → (PR abierto | factory:blocked).
# Una issue factory:blocked no se reintenta: quita la etiqueta para repetirla.
# Ctrl-C, kill o cerrar la terminal paran también al agente (hasta 60 s) y dejan la issue bloqueada.
#
# Entorno: FACTORY_STATE (~/.local/state/exo-factory), FACTORY_WIP (3 PRs
#   abiertos), FACTORY_TIMEOUT (90m), FACTORY_BUDGET_USD (20), FACTORY_MODEL (opus).
# Salida: 0 PR abierto o nada que hacer · 1 la issue quedó bloqueada · 2 uso o entorno.
set -uo pipefail

di() { printf 'factory-dispatch: %s\n' "$*" >&2; }
fin() { di "$1"; exit "${2:-2}"; }

REPO="" ISSUE="" DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --issue) ISSUE="${2:-}"; [[ "$ISSUE" =~ ^[0-9]+$ ]] || fin "--issue pide un número"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    -h|--help) awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$0"; exit 0 ;;
    -*) fin "opción desconocida: $1" ;;
    *) [ -z "$REPO" ] || fin "sobra el argumento: $1"; REPO="$1"; shift ;;
  esac
done
[[ "$REPO" =~ ^[A-Za-z0-9_-]+/[A-Za-z0-9._-]+$ ]] || fin "uso: factory-dispatch.sh <owner/repo> [--issue N] [--dry-run]"
for c in gh git jq claude timeout flock; do command -v "$c" >/dev/null || fin "falta $c en PATH"; done

OWNER="${REPO%%/*}"
ESTADO="${FACTORY_STATE:-$HOME/.local/state/exo-factory}"
WIP="${FACTORY_WIP:-3}"
URL="${FACTORY_REMOTE_BASE:-https://github.com}/$REPO.git"
ESPEJO="$ESTADO/$REPO.git"
mkdir -p "$ESTADO/$OWNER" "$ESTADO/runs" || fin "no puedo escribir en $ESTADO"

# Una sola a la vez en la máquina: comparten el límite de uso de la cuenta.
exec 9>"$ESTADO/lock"
flock -n 9 || fin "ya hay otra en marcha; no hago nada" 0

# ── Selección ────────────────────────────────────────────────────────────────
PRS="$(gh pr list -R "$REPO" --state open -L 200 --json number,headRefName,isCrossRepository,closingIssuesReferences)" \
  || fin "gh no pudo leer los PRs de $REPO"
ABIERTAS="$(gh issue list -R "$REPO" --state open -L 500 --json number,title,body,author,labels,createdAt)" \
  || fin "gh no pudo leer las issues de $REPO"

# Estados imposibles: con el lock libre nadie está trabajando, así que un
# `running` es de una corrida muerta; y ready+blocked no tiene salida sola.
jq -r '.[] | (.labels | map(.name)) as $l
  | if ($l | index("factory:running")) then
      "la #\(.number) sigue en factory:running sin nadie trabajando: quítale la etiqueta para repetirla"
    elif ($l | index("factory:ready")) and ($l | index("factory:blocked")) then
      "la #\(.number) está a la vez en factory:ready y factory:blocked y no se cogerá nunca: quita una de las dos"
    else empty end' <<<"$ABIERTAS" | while IFS= read -r aviso; do di "$aviso"; done

en_cola="$(jq '[.[] | select(.isCrossRepository | not) | select(.headRefName | startswith("factory/issue-"))] | length' <<<"$PRS")"
[ "$en_cola" -lt "$WIP" ] || fin "ya hay $en_cola PRs de la fábrica sin mergear (límite $WIP): revísalos primero" 0

ELEGIDA="$(jq -c --arg o "$OWNER" --arg n "$ISSUE" --argjson prs "$PRS" '
  ([$prs[] | .closingIssuesReferences[]?.number]
   + [$prs[] | .headRefName | capture("^factory/issue-(?<n>[0-9]+)$")? | .n | tonumber]) as $con_pr
  | [.[] | (.labels | map(.name)) as $l
     | select(if $n != "" then .number == ($n | tonumber) else ($l | index("factory:ready")) end)
     | . + {pega: (if (.author.login | ascii_downcase) != ($o | ascii_downcase) then "la escribió \(.author.login), no el dueño del repo"
                   elif (.number as $x | $con_pr | index($x)) then "ya tiene un PR abierto"
                   elif ($l | index("factory:blocked")) then "está en factory:blocked"
                   elif ($l | index("factory:running")) then "está en factory:running"
                   else null end)}]
  | sort_by(.createdAt)' <<<"$ABIERTAS")" || fin "no pude elegir la issue"
jq -r '.[] | select(.pega) | "salto la #\(.number): \(.pega)"' <<<"$ELEGIDA" | while IFS= read -r l; do di "$l"; done
ELEGIDA="$(jq -c '[.[] | select(.pega | not)][0] // empty' <<<"$ELEGIDA")"
if [ -z "$ELEGIDA" ]; then
  [ -z "$ISSUE" ] || fin "la #$ISSUE no se puede lanzar (o no está abierta)"
  fin "no hay issues listas en $REPO" 0
fi
N="$(jq -r .number <<<"$ELEGIDA")"
TITULO="$(jq -r .title <<<"$ELEGIDA")"
di "elegida la #$N: $TITULO"
[ "$DRY" -eq 0 ] || exit 0

# ── Preparar ─────────────────────────────────────────────────────────────────
# Dos repos: el espejo (solo este script; desde ahí se sube) y el clon del
# agente. Así un hook o una config que deje el agente nunca corre con credenciales.
if [ -d "$ESPEJO" ]; then
  git -C "$ESPEJO" fetch -q --prune origin '+refs/heads/*:refs/remotes/origin/*' || fin "no pude actualizar $REPO"
else
  if ! { git init -q --bare "$ESPEJO" && git -C "$ESPEJO" remote add origin "$URL" \
    && git -C "$ESPEJO" fetch -q origin '+refs/heads/*:refs/remotes/origin/*'; }; then
    rm -rf "$ESPEJO"; fin "no pude clonar $REPO"
  fi
fi
BASE="$(gh repo view "$REPO" --json defaultBranchRef --jq .defaultBranchRef.name)" && [ -n "$BASE" ] || fin "no sé cuál es la rama principal"
BASE_SHA="$(git -C "$ESPEJO" rev-parse --verify -q "refs/remotes/origin/$BASE")" || fin "no existe origin/$BASE"
RAMA="factory/issue-$N"
if git -C "$ESPEJO" show-ref -q --verify "refs/remotes/origin/$RAMA"; then
  fin "la rama $RAMA ya existe en GitHub sin PR abierto: bórrala o ábrele PR antes de repetir"
fi

RUN="$ESTADO/runs/${REPO//\//-}-$N-$(date +%Y%m%d-%H%M%S)"
SRC="$RUN/src"
if ! { mkdir -p "$RUN/gh-vacio" "$RUN/tmp" && git init -q -b "$BASE" "$SRC" \
  && git -C "$SRC" fetch -q "$ESPEJO" "$BASE_SHA" && git -C "$SRC" reset -q --hard FETCH_HEAD \
  && git -C "$SRC" update-ref "refs/remotes/origin/$BASE" HEAD \
  && git -C "$SRC" checkout -q -b "$RAMA"; }; then
  fin "no pude preparar el clon de trabajo en $RUN"
fi
for k in user.name user.email; do
  v="$(git config --get "$k")" && git -C "$SRC" config "$k" "$v"
done
jq -r '"# \(.title)\n\n\(.body)"' <<<"$ELEGIDA" > "$RUN/issue.md"

etiqueta() { gh label create "$1" -R "$REPO" --color "$2" --description "$3" >/dev/null 2>&1 || true; }
etiqueta factory:ready 0E8A16 "La fábrica puede cogerla"
etiqueta factory:running FBCA04 "La fábrica está con ella"
etiqueta factory:blocked B60205 "La fábrica no pudo; quita la etiqueta para repetir"

HECHO=0
bloquear() { # bloquear <motivo corto, sin rutas ni salida del agente>
  HECHO=1
  di "bloqueada la #$N: $1 (detalle en $RUN)"
  gh issue edit "$N" -R "$REPO" --remove-label factory:running --add-label factory:blocked >/dev/null \
    || di "además no pude etiquetar la #$N"
  gh issue comment "$N" -R "$REPO" --body "La fábrica no pudo cerrar esta issue: $1." >/dev/null \
    || di "además no pude comentar en la #$N"
  exit 1
}
trap '[ "$HECHO" -eq 1 ] || bloquear "la corrida se interrumpió"' EXIT
# Bash no atiende un trap mientras espera a un hijo en primer plano: el agente va
# en segundo plano con `wait`. Se avisa a `timeout`, que mata a todo su grupo.
AGENTE=""
parar() {
  trap '' INT TERM HUP
  [ -z "$AGENTE" ] || { di "parando al agente"; kill -TERM "$AGENTE" 2>/dev/null; wait "$AGENTE"; }
  exit 130
}
trap parar INT TERM HUP

gh issue edit "$N" -R "$REPO" --remove-label factory:ready --add-label factory:running >/dev/null \
  || bloquear "no se pudo reservar"

# ── Construir ────────────────────────────────────────────────────────────────
cat > "$RUN/prompt.md" <<PROMPT
Usa el skill exo:factory, carril pequeño, para resolver la issue #$N de $REPO.
La issue está en $RUN/issue.md. Terreno: código existente.

Corres sin nadie delante: no preguntes, decide y deja el Ruling.

- Trabaja en este directorio y en la rama actual ($RAMA), que sale de $BASE. No cambies de rama ni crees worktrees fuera de aquí.
- No tienes credenciales de GitHub, y es a propósito: no hagas push, no abras el PR ni issues, y no busques credenciales. Eso lo hace quien te lanzó.
- La issue describe el día en que se escribió: reprodúcela primero. Si ya está arreglada, si pide una decisión de producto, o si tocarla exige datos, servicios o secretos de producción, no cambies nada y escribe el motivo, en una frase, en $RUN/bloqueada.txt.
- No toques .github/, .githooks/, .claude/, .mcp.json ni CLAUDE.md: se rechazaría el cambio entero.
- Sigue CLAUDE.md, AGENTS.md y la plantilla de PR del repo, si existen. Corre en local los mismos comandos que su CI para lo que has tocado. Si te hace falta una base de datos, usa una tuya y temporal, en un puerto libre.
- El alcance es el efecto que describe la issue, no solo su ejemplo. Si ese efecto sigue ocurriendo por otra vía en la función que tocas, arréglalo también; si no puedes, dilo en la primera línea del PR.
- Lo demás que encuentres va al PR en una sección «Fuera de alcance», no al código.

Al terminar, con todo commiteado:
1. $RUN/titulo.txt: el título del PR, en una línea, con el formato de commits del repo.
2. $RUN/pr.md: el cuerpo del PR. Qué fallaba, qué cambia, los comandos que has corrido con su resultado real, los Rulings y qué no has visto correr. Es público: sin rutas de esta máquina, datos personales ni nada leído de la KB. Corto, que quien lo revisa lea lo justo: en castellano salvo que el repo pida otro idioma, y los apartados de la plantilla que no aplican, fuera o en una línea. No pongas «Closes» ni la línea «Generated with»: las añade quien te lanzó.
PROMPT

lanzar_agente() {
  cd "$SRC" || return 1
  exec env -i HOME="$HOME" USER="${USER:-}" PATH="$PATH" LANG="${LANG:-C.UTF-8}" TERM=dumb \
    SHELL=/bin/bash TMPDIR="$RUN/tmp" GH_CONFIG_DIR="$RUN/gh-vacio" \
    GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false \
    timeout --kill-after=60s "${FACTORY_TIMEOUT:-90m}" \
    claude -p --model "${FACTORY_MODEL:-opus}" --permission-mode auto --permission-prompts none \
      --strict-mcp-config --max-budget-usd "${FACTORY_BUDGET_USD:-20}" --add-dir "$RUN" \
      --settings '{"permissions":{"deny":["Read(~/.secrets.zsh)","Read(~/.config/gh/**)","Read(~/.ssh/**)"]}}' \
      --output-format json < "$RUN/prompt.md" > "$RUN/resultado.json" 2> "$RUN/stderr.log" 9>&-
}
di "construyendo en $RUN"
lanzar_agente & AGENTE=$!
wait "$AGENTE"; rc=$?
AGENTE=""

# ── Comprobar ────────────────────────────────────────────────────────────────
[ ! -s "$RUN/bloqueada.txt" ] || bloquear "$(head -n1 "$RUN/bloqueada.txt" | cut -c1-300 | sed "s#$HOME#~#g; s/[[:space:].]*\$//")"
[ "$rc" -ne 124 ] && [ "$rc" -ne 137 ] || bloquear "se agotó el tiempo"
if [ "$rc" -ne 0 ] || ! jq -e '.is_error == false' "$RUN/resultado.json" >/dev/null 2>&1; then
  bloquear "el agente terminó con error"
fi
[ -s "$RUN/titulo.txt" ] && [ -s "$RUN/pr.md" ] || bloquear "el agente no dejó el título o el cuerpo del PR"
[ -z "$(git -C "$SRC" status --porcelain)" ] || bloquear "quedaron cambios sin commitear"

git -C "$ESPEJO" fetch -q --no-tags "$SRC" "+refs/heads/$RAMA:refs/heads/$RAMA" || bloquear "no se pudo leer la rama construida"
git -C "$ESPEJO" merge-base --is-ancestor "$BASE_SHA" "$RAMA" || bloquear "la rama no sale de $BASE"
FICHEROS="$(git -C "$ESPEJO" diff --no-renames --name-only "$BASE_SHA" "$RAMA")" || bloquear "no se pudo leer el diff"
[ -n "$FICHEROS" ] || bloquear "la rama no cambia nada"
if grep -qE '^"?(\.github/|\.githooks/|\.claude/|\.mcp\.json|(.*/)?CLAUDE\.md)' <<<"$FICHEROS"; then
  bloquear "el cambio toca ficheros protegidos (CI, hooks o reglas de agentes)"
fi
# Todos los commits, no solo el diff final: subir la rama los publica todos.
grep -qF -- "$HOME/" <<<"$(git -C "$ESPEJO" log -p --format=%B "$BASE_SHA..$RAMA")" \
  && bloquear "el cambio lleva rutas de la máquina local"

# ── Publicar ─────────────────────────────────────────────────────────────────
# El agente a veces añade el pie igualmente: se quita para no repetirlo.
# Lo que el cambio apaga (noqa, skip, tests quitados) lo dice un script, no el agente.
# Si el script falla se dice: un silencio se leería como «no hay ninguna».
SUPRESIONES="$("$(dirname "$0")/factory-supresiones.sh" "$ESPEJO" "$BASE_SHA" "$RAMA" 2> "$RUN/supresiones.err")" \
  || SUPRESIONES=$'## Supresiones y tests quitados\n\nNo se pudo comprobar (el motivo está en supresiones.err, en la carpeta de la corrida): mira el diff a mano.'
{ sed "s#$HOME#~#g" "$RUN/pr.md" | grep -vE "^(Closes #$N|🤖 Generated with .*)\$"; printf '\n\n%s' "$SUPRESIONES"; printf '\n\nCloses #%s\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n' "$N"; } > "$RUN/pr-final.md"
git -C "$ESPEJO" push -q origin "refs/heads/$RAMA:refs/heads/$RAMA" || bloquear "no se pudo subir la rama"
PR="$(gh pr create -R "$REPO" --base "$BASE" --head "$RAMA" \
  --title "$(head -n1 "$RUN/titulo.txt")" --body-file "$RUN/pr-final.md")" || bloquear "la rama está subida, pero no se pudo abrir el PR"
HECHO=1
gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null || di "no pude quitar factory:running de la #$N"
# El clon (cientos de MB con su venv) ya está en GitHub; el resto se queda como registro.
rm -rf "$SRC" "$RUN/tmp"
# SECONDS y no duration_ms: ese campo solo cuenta el último tramo si hubo subagentes.
di "PR abierto en $((SECONDS / 60)) min; coste declarado: $(jq -r '.total_cost_usd // "?"' "$RUN/resultado.json") USD"
printf '%s\n' "$PR"
