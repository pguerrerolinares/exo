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
# solo entran issues escritas por el dueño del repo, con los comentarios del dueño
# y sin los de nadie más.
#
# Uso: scripts/factory-dispatch.sh <owner/repo> [--issue N] [--dry-run]
#   Sin --issue: la issue más antigua con la etiqueta factory:ready.
#   Con --issue: esa, sin exigir la etiqueta (lanzamiento a mano).
#
# El PR lleva al final la sección «Supresiones y tests quitados»: lo que el cambio
# apaga (lint, tipos, tests saltados o quitados), sacado del diff por
# factory-supresiones.sh, y las capturas de referencia (Roborazzi) que cambian.
# Informa, no bloquea.
#
# Repos Android: el adb 5037 puede ver el móvil del dueño, así que el agente lleva
# un puerto adb propio y sin mDNS, Maestro (que solo habla con el 5037) no le
# arranca y Gradle no encuentra la clave de firma. No usa emulador: lo que haya
# que ver en un dispositivo queda dicho en el PR.
#
# Etiquetas: factory:ready → factory:running → (PR abierto | factory:blocked |
# factory:resolved, si el agente ve que ya está arreglada; no la cierra).
# En las dos últimas, la issue recibe el motivo y el informe entero del agente,
# salvo que `exo secrets` encuentre un secreto. No se reintentan: quita la
# etiqueta para repetirla.
# Si el agente acaba con error (límite de uso, caída del servicio), la issue vuelve
# a factory:ready sin comentario: no es culpa suya. Igual con Ctrl-C, kill o cerrar
# la terminal, que paran también al agente (hasta 60 s). Lanzada con --issue y sin
# la etiqueta, se queda sin ella. Agotar el tiempo o el presupuesto sí la bloquea.
#
# Si la rama factory/issue-N ya existe sin PR abierto, la issue se bloquea y la cola
# sigue; con --issue es un error de uso y no se toca.
#
# Antes de subir la rama, sus commits enteros y el texto del PR pasan por `exo secrets`:
# un hallazgo la bloquea con un motivo fijo y sin informe.
#
# Entorno: FACTORY_STATE (~/.local/state/exo-factory), FACTORY_WIP (3 PRs
#   abiertos), FACTORY_TIMEOUT (90m), FACTORY_BUDGET_USD (20), FACTORY_MODEL (opus),
#   FACTORY_ADB_PORT (5137; el 5037 se rechaza).
# Salida: 0 PR abierto (o --dry-run con issue elegida) · 1 la issue quedó bloqueada o ya
#   resuelta · 2 uso o entorno · 3 error del agente, issue devuelta · 4 no lanzó nada (otra
#   en marcha, tope de PRs o sin issues listas) · 130 señal, issue devuelta.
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
for c in gh git jq claude exo timeout flock; do command -v "$c" >/dev/null || fin "falta $c en PATH"; done
exo secrets --help >/dev/null 2>&1 || fin "exo no arranca o no trae «exo secrets»: sin él no se puede publicar ningún informe"

OWNER="${REPO%%/*}"
ESTADO="${FACTORY_STATE:-$HOME/.local/state/exo-factory}"
WIP="${FACTORY_WIP:-3}"
URL="${FACTORY_REMOTE_BASE:-https://github.com}/$REPO.git"
ESPEJO="$ESTADO/$REPO.git"
ADB_PUERTO="${FACTORY_ADB_PORT:-5137}"
[[ "$ADB_PUERTO" =~ ^[1-9][0-9]{3,4}$ ]] && [ "$ADB_PUERTO" -ne 5037 ] && [ "$ADB_PUERTO" -le 65535 ] || fin "FACTORY_ADB_PORT pide un puerto que no sea el 5037"
MARCA='<!-- exo-factory -->' # primera línea de todo comentario de la fábrica: sale con la cuenta del dueño
mkdir -p "$ESTADO/$OWNER" "$ESTADO/runs" || fin "no puedo escribir en $ESTADO"

# Una sola a la vez en la máquina: comparten el límite de uso de la cuenta.
exec 9>"$ESTADO/lock"
flock -n 9 || fin "ya hay otra en marcha; no hago nada" 4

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
    elif ($l | index("factory:ready")) and (($l | index("factory:blocked")) or ($l | index("factory:resolved"))) then
      "la #\(.number) está a la vez en factory:ready y factory:blocked o factory:resolved y no se cogerá nunca: quita una de las dos"
    else empty end' <<<"$ABIERTAS" | while IFS= read -r aviso; do di "$aviso"; done

en_cola="$(jq '[.[] | select(.isCrossRepository | not) | select(.headRefName | startswith("factory/issue-"))] | length' <<<"$PRS")"
[ "$en_cola" -lt "$WIP" ] || fin "ya hay $en_cola PRs de la fábrica sin mergear (límite $WIP): revísalos primero" 4

ELEGIDA="$(jq -c --arg o "$OWNER" --arg n "$ISSUE" --argjson prs "$PRS" '
  ([$prs[] | .closingIssuesReferences[]?.number]
   + [$prs[] | .headRefName | capture("^factory/issue-(?<n>[0-9]+)$")? | .n | tonumber]) as $con_pr
  | [.[] | (.labels | map(.name)) as $l
     | select(if $n != "" then .number == ($n | tonumber) else ($l | index("factory:ready")) end)
     | . + {pega: (if (.author.login | ascii_downcase) != ($o | ascii_downcase) then "la escribió \(.author.login), no el dueño del repo"
                   elif (.number as $x | $con_pr | index($x)) then "ya tiene un PR abierto"
                   elif ($l | index("factory:blocked")) then "está en factory:blocked"
                   elif ($l | index("factory:resolved")) then "está en factory:resolved"
                   elif ($l | index("factory:running")) then "está en factory:running"
                   else null end)}]
  | sort_by(.createdAt)' <<<"$ABIERTAS")" || fin "no pude elegir la issue"
jq -r '.[] | select(.pega) | "salto la #\(.number): \(.pega)"' <<<"$ELEGIDA" | while IFS= read -r l; do di "$l"; done
ELEGIDA="$(jq -c '[.[] | select(.pega | not)][0] // empty' <<<"$ELEGIDA")"
if [ -z "$ELEGIDA" ]; then
  [ -z "$ISSUE" ] || fin "la #$ISSUE no se puede lanzar (o no está abierta)"
  fin "no hay issues listas en $REPO" 4
fi
N="$(jq -r .number <<<"$ELEGIDA")"
FIRMADA="$(jq -r '.labels | map(.name) | index("factory:ready") != null' <<<"$ELEGIDA")"
TITULO="$(jq -r .title <<<"$ELEGIDA")"
di "elegida la #$N: $TITULO"
[ "$DRY" -eq 0 ] || exit 0
# Los comentarios antiguos de la fábrica no llevan la marca: se reconocen por su frase.
COMENTARIOS="$(gh issue view "$N" -R "$REPO" --json comments | jq -r --arg o "$OWNER" --arg m "$MARCA" '
  [.comments[] | select((.author.login | ascii_downcase) == ($o | ascii_downcase))
   | select(.body | (startswith($m) or startswith("La fábrica no pudo cerrar esta issue: ")) | not)
   | "### \(.createdAt)\n\n\(.body)"] | if length > 0 then "\n## Comentarios del dueño\n\n" + join("\n\n") else "" end')" \
  || fin "gh no pudo leer los comentarios de la #$N"

# ── Preparar ─────────────────────────────────────────────────────────────────
# Dos repos: el espejo (solo este script; desde ahí se sube) y el clon del
# agente. Así un hook o una config que deje el agente nunca corre con credenciales.
BASE="$(gh repo view "$REPO" --json defaultBranchRef --jq .defaultBranchRef.name)" && [ -n "$BASE" ] || fin "no sé cuál es la rama principal"
"$(dirname "$0")/factory-espejo.sh" "$URL" "$ESPEJO" "$BASE" || fin "no pude clonar o actualizar $REPO"
BASE_SHA="$(git -C "$ESPEJO" rev-parse --verify -q "refs/remotes/origin/$BASE")" || fin "no existe origin/$BASE"
RAMA="factory/issue-$N"
RAMA_VIVA=""
if git -C "$ESPEJO" show-ref -q --verify "refs/remotes/origin/$RAMA"; then
  RAMA_VIVA="la rama $RAMA ya existe en GitHub sin PR abierto: bórrala o ábrele PR antes de repetir"
  [ -z "$ISSUE" ] || fin "$RAMA_VIVA"
fi

RUN="$ESTADO/runs/${REPO//\//-}-$N-$(date +%Y%m%d-%H%M%S)"
# La carpeta se llama como el repo: por ella encuentra `exo` las reglas y los apuntes del
# proyecto, porque el clon no tiene remoto. Bajo src/ no choca con las demás de la corrida.
SRC="$RUN/src/${REPO#*/}"
if ! { mkdir -p "$RUN/gh-vacio" "$RUN/tmp" "$RUN/comentario" && git init -q -b "$BASE" "$SRC" \
  && git -C "$SRC" fetch -q "$ESPEJO" "$BASE_SHA" && git -C "$SRC" reset -q --hard FETCH_HEAD \
  && git -C "$SRC" update-ref "refs/remotes/origin/$BASE" HEAD \
  && git -C "$SRC" checkout -q -b "$RAMA"; }; then
  fin "no pude preparar el clon de trabajo en $RUN"
fi
for k in user.name user.email; do
  v="$(git config --get "$k")" && git -C "$SRC" config "$k" "$v"
done
jq -r '"# \(.title)\n\n\(.body)"' <<<"$ELEGIDA" > "$RUN/issue.md"
printf '%s\n' "$COMENTARIOS" >> "$RUN/issue.md"

etiqueta() { gh label create "$1" -R "$REPO" --color "$2" --description "$3" >/dev/null 2>&1 || true; }
etiqueta factory:ready 0E8A16 "La fábrica puede cogerla"
etiqueta factory:running FBCA04 "La fábrica está con ella"
etiqueta factory:blocked B60205 "La fábrica no pudo; quita la etiqueta para repetir"
etiqueta factory:resolved 1D76DB "La fábrica cree que ya está resuelta; ciérrala o quita la etiqueta para repetir"

# Un servidor adb viejo en este puerto pudo arrancar con mDNS y ver el móvil.
parar_adb() { (exec 3<>"/dev/tcp/127.0.0.1/$ADB_PUERTO" && printf '0009host:kill' >&3 && timeout 5 cat <&3) >/dev/null 2>&1 || true; }
HECHO=0
sin_rutas() { # del clon, relativas; la carpeta temporal de Claude lleva el home con guiones
  local t; t="$(cat)"
  t="${t//"$SRC/"/}"; t="${t//"$RUN"/<corrida>}"; t="${t//"$HOME"/'~'}"; t="${t//"${HOME//\//-}"/-home}"
  # La marca haría callar a `exo secrets`. Se cambia al final y no se borra: borrarla podría juntar otra.
  printf '%s' "${t//allow-secret/allow_secret}"
}
bloquear() { # bloquear <motivo> [factory:resolved | sin-informe]
  local eti="${2:-factory:blocked}" frase="La fábrica no pudo cerrar esta issue" informe texto cuerpo="$RUN/comentario/comentario.md" con_informe=1
  [ "$eti" != sin-informe ] || { eti=factory:blocked; con_informe=0; }
  [ "$eti" = factory:blocked ] || frase="La fábrica no ha cambiado nada: cree que esta issue ya está resuelta"
  # Una señal a medias no puede devolverla además: quedaría en ready y blocked, que no tiene salida.
  trap '' INT TERM HUP; HECHO=1
  di "$eti la #$N: $1 (detalle en $RUN)"
  gh issue edit "$N" -R "$REPO" --remove-label factory:running --add-label "$eti" >/dev/null \
    || di "además no pude etiquetar la #$N"
  informe=""; [ "$con_informe" -eq 0 ] || informe="$(jq -r '.result // empty' "$RUN/resultado.json" 2>/dev/null)"
  texto="$MARCA"$'\n'"$frase: $1.${informe:+$'\n\n---\n\nInforme del agente:\n\n'$informe}"
  sin_rutas <<<"$texto" > "$cuerpo"
  # `exo secrets` solo mira .md y no conoce las claves de firma de Android.
  { exo secrets --kb "$RUN/comentario" >/dev/null 2> "$RUN/secretos.err" && ! grep -qiE '(store|key)Password[^[:alnum:]]*[=:]' "$cuerpo"; } \
    || printf '%s\n%s. El motivo y el informe no se publican porque no pasaron la búsqueda de secretos, o no se pudo hacer: están en la carpeta de la corrida.' "$MARCA" "$frase" > "$cuerpo"
  # GitHub corta en 65536 caracteres. Después de buscar secretos: recortar antes podría partir uno.
  texto="$(cat "$cuerpo")"
  [ "${#texto}" -le 60000 ] || printf '%s\n\n… recortado: el resto está en la carpeta de la corrida.' "${texto:0:60000}" > "$cuerpo"
  gh issue comment "$N" -R "$REPO" --body-file "$cuerpo" >/dev/null \
    || di "además no pude comentar en la #$N"
  exit 1
}
devolver() { # devolver <motivo> <salida>: la issue queda como estaba y sin comentario
  local poner=(); [ "$FIRMADA" != true ] || poner=(--add-label factory:ready)
  HECHO=1
  gh issue edit "$N" -R "$REPO" --remove-label factory:running "${poner[@]}" >/dev/null \
    || di "no pude devolver la #$N: sigue en factory:running; quítale la etiqueta a mano"
  rm -rf "$RUN/src" "$RUN/tmp" # se repite desde cero, y cada clon son cientos de MB
  di "$1 con la #$N; la issue vuelve a como estaba (detalle en $RUN)"
  exit "$2"
}
# La rama no se queda en el espejo: si alguien la reescribe en GitHub, `tanda` vería ahí trabajo sin subir.
trap 'parar_adb; git -C "$ESPEJO" update-ref -d "refs/heads/$RAMA"; [ "$HECHO" -eq 1 ] || bloquear "la corrida se interrumpió"' EXIT
# Bash no atiende un trap mientras espera a un hijo en primer plano: el agente va
# en segundo plano con `wait`. Se avisa a `timeout`, que mata a todo su grupo.
AGENTE=""
parar() {
  trap '' INT TERM HUP
  [ -z "$AGENTE" ] || { di "parando al agente"; kill -TERM "$AGENTE" 2>/dev/null; wait "$AGENTE"; }
  devolver "me pararon" 130
}
trap parar INT TERM HUP

gh issue edit "$N" -R "$REPO" --remove-label factory:ready --add-label factory:running >/dev/null \
  || bloquear "no se pudo reservar"
# Desde la cola se bloquea: saliendo con 2 se elegiría siempre la misma y las de detrás no saldrían nunca.
[ -z "$RAMA_VIVA" ] || { rm -rf "$RUN/src"; bloquear "$RAMA_VIVA"; }

# ── Construir ────────────────────────────────────────────────────────────────
ANDROID=""
[ -z "$(git -C "$SRC" ls-files '*AndroidManifest.xml')" ] || ANDROID='- Es un repo Android, y el móvil personal del dueño está conectado a esta máquina: no uses adb, emuladores ni Maestro, ni scripts que los llamen, aunque el CLAUDE.md los ofrezca. Comprueba con tests JVM y capturas de Roborazzi, y di en el PR qué falta por ver en un dispositivo.
- No tienes la clave de firma, y es a propósito: no la busques. Pasa a Gradle las mismas opciones que su CI (en bizkaia-now, -Pbizkaianow.keystoreProperties=/nonexistent).
- Regraba solo las capturas de referencia que el cambio obliga a cambiar, y di en el PR por qué cambia cada grupo.
'
cat > "$RUN/prompt.md" <<PROMPT
Usa el skill exo:factory, carril pequeño, para resolver la issue #$N de $REPO.
La issue está en $RUN/issue.md, con los comentarios de su dueño: pueden corregir o ampliar el cuerpo. Terreno: código existente.

Corres sin nadie delante: no preguntes, decide y deja el Ruling.

- Trabaja en este directorio y en la rama actual ($RAMA), que sale de $BASE. No cambies de rama ni crees worktrees fuera de aquí.
- No tienes credenciales de GitHub, y es a propósito: no hagas push, no abras el PR ni issues, y no busques credenciales. Eso lo hace quien te lanzó.
- La issue describe el día en que se escribió: reprodúcela primero. Si no queda nada vivo ni en el cuerpo ni en los comentarios, no cambies nada y escribe qué la arregló, en una frase, en $RUN/resuelta.txt. Si pide una decisión de producto, o si tocarla exige datos, servicios o secretos de producción, no cambies nada y escribe el motivo, en una frase, en $RUN/bloqueada.txt.
- Si acabas sin PR, tu mensaje final se publica entero en la issue: ahí va el informe (caminos con pros y contras y tu recomendación, qué has corrido, qué has visto de paso), con las mismas reglas que el cuerpo del PR.
- No toques .github/, .githooks/, .claude/, .mcp.json ni CLAUDE.md: se rechazaría el cambio entero.
$ANDROID- Sigue CLAUDE.md, AGENTS.md y la plantilla de PR del repo, si existen. Corre en local los mismos comandos que su CI para lo que has tocado. Si te hace falta una base de datos, usa una tuya y temporal, en un puerto libre.
- El alcance es el efecto que describe la issue, no solo su ejemplo. Si ese efecto sigue ocurriendo por otra vía en la función que tocas, arréglalo también; si no puedes, dilo en la primera línea del PR.
- Lo demás que encuentres va al PR en una sección «Fuera de alcance», no al código.

Al terminar, con todo commiteado:
1. $RUN/titulo.txt: el título del PR, en una línea, con el formato de commits del repo.
2. $RUN/pr.md: el cuerpo del PR. Qué fallaba, qué cambia, los comandos que has corrido con su resultado real, los Rulings y qué no has visto correr. Es público: sin rutas de esta máquina, datos personales ni nada leído de la KB, y con @anotaciones de código siempre entre backticks (GitHub avisa a quien se llame así). Corto, que quien lo revisa lea lo justo: en castellano salvo que el repo pida otro idioma, y los apartados de la plantilla que no aplican, fuera o en una línea. No pongas «Closes» ni la línea «Generated with»: las añade quien te lanzó.
PROMPT

# MAESTRO_OPTS lleva una opción que la JVM no conoce: Maestro falla al arrancar, se
# llame como se llame. GRADLE_OPTS vale aunque el agente olvide el -P; con
# ORG_GRADLE_PROJECT_ no serviría, porque el sh de gradlew tira los nombres con punto.
# Los deny de Read cubren esa herramienta y `cat`, no un intérprete que abra el
# fichero. Los de Bash son los guiones de bizkaia-now que llegan al adb: varios se
# ponen su propio puerto y hablan con el 5037, y el entorno no los para. Van por
# nombre porque gen-api-client.sh, en la misma carpeta, sí hace falta; uno nuevo
# hay que añadirlo aquí.
lanzar_agente() {
  cd "$SRC" || return 1
  exec env -i HOME="$HOME" USER="${USER:-}" PATH="$PATH" LANG="${LANG:-C.UTF-8}" TERM=dumb \
    SHELL=/bin/bash TMPDIR="$RUN/tmp" GH_CONFIG_DIR="$RUN/gh-vacio" \
    GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false \
    ANDROID_ADB_SERVER_PORT="$ADB_PUERTO" ADB_MDNS=0 ADB_MDNS_AUTO_CONNECT=0 \
    MAESTRO_OPTS=--vetado-por-la-fabrica \
    GRADLE_OPTS=-Dorg.gradle.project.bizkaianow.keystoreProperties=/nonexistent \
    timeout --kill-after=60s "${FACTORY_TIMEOUT:-90m}" \
    claude -p --model "${FACTORY_MODEL:-opus}" --permission-mode auto --permission-prompts none \
      --strict-mcp-config --max-budget-usd "${FACTORY_BUDGET_USD:-20}" --add-dir "$RUN" \
      --settings '{"permissions":{"deny":["Read(~/.secrets.zsh)","Read(~/.config/gh/**)","Read(~/.ssh/**)","Read(~/.android/*.jks)","Read(~/.android/bizkaianow-keystore.properties)","Bash(*sesion.sh*)","Bash(*/e2e.sh*)","Bash(*e2e-*.sh*)","Bash(*geometria.sh*)","Bash(*entre-flujos.sh*)","Bash(*promo.sh*)","Bash(*scripts/measure/*.sh*)"]}}' \
      --output-format json < "$RUN/prompt.md" > "$RUN/resultado.json" 2> "$RUN/stderr.log" 9>&-
}
di "construyendo en $RUN"
printf '%s\n' "${FACTORY_BUDGET_USD:-20}" > "$RUN/presupuesto" # lo que cuenta si acaba sin declarar coste
parar_adb
lanzar_agente & AGENTE=$!
wait "$AGENTE"; rc=$?
AGENTE=""

# ── Comprobar ────────────────────────────────────────────────────────────────
motivo() { sed -z 's/[[:space:].]*$//' "$1"; }
[ ! -s "$RUN/bloqueada.txt" ] || bloquear "$(motivo "$RUN/bloqueada.txt")"
[ ! -s "$RUN/resuelta.txt" ] || bloquear "$(motivo "$RUN/resuelta.txt")" factory:resolved
[ "$rc" -ne 124 ] && [ "$rc" -ne 137 ] || bloquear "se agotó el tiempo"
[ "$(jq -r '.subtype? // empty' "$RUN/resultado.json" 2>/dev/null)" != error_max_budget_usd ] || bloquear "se agotó el presupuesto"
if [ "$rc" -ne 0 ] || ! jq -e '.is_error == false' "$RUN/resultado.json" >/dev/null 2>&1; then
  devolver "el agente terminó con error" 3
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
# Lo que el cambio apaga (noqa, skip, tests quitados) y las capturas que cambian lo dice un script, no el agente.
# Si el script falla se dice: un silencio se leería como «no hay ninguna».
SUPRESIONES="$("$(dirname "$0")/factory-supresiones.sh" "$ESPEJO" "$BASE_SHA" "$RAMA" 2> "$RUN/supresiones.err")" \
  || SUPRESIONES=$'## Supresiones, tests quitados y capturas\n\nNo se pudo comprobar (el motivo está en supresiones.err, en la carpeta de la corrida): mira el diff a mano.'
{ sed "s#$HOME#~#g" "$RUN/pr.md" | grep -vE "^(Closes #$N|🤖 Generated with .*)\$"; printf '\n\n%s' "$SUPRESIONES"; printf '\n\nCloses #%s\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n' "$N"; } > "$RUN/pr-final.md"
# `exo secrets` solo lee .md. --text: un fichero que git dé por binario también se sube.
# -m: lo que cambie un merge. La marca allow-secret la podría haber puesto el agente.
if ! { mkdir -p "$RUN/publicar" && {
  git -C "$ESPEJO" log --format=%B "$BASE_SHA..$RAMA" \
    && git -C "$ESPEJO" log -p -m --text --no-color --no-ext-diff --no-textconv --format= "$BASE_SHA..$RAMA" | sed -n 's/^+//p' \
    && head -n1 "$RUN/titulo.txt" && cat "$RUN/pr-final.md"
} | sed 's/allow-secret/allow_secret/g' > "$RUN/publicar/todo.md" \
  && exo secrets --kb "$RUN/publicar" >/dev/null 2> "$RUN/secretos.err"; }; then
  bloquear "el cambio o el texto del PR no pasó la búsqueda de secretos, o no se pudo hacer: el detalle está en la carpeta de la corrida" sin-informe
fi
rm -rf "$RUN/publicar"
# Desde aquí una señal ya no devuelve la issue: con la rama subida y sin PR, la
# siguiente corrida saldría siempre con 2. Son segundos.
trap '' INT TERM HUP
git -C "$ESPEJO" push -q origin "refs/heads/$RAMA:refs/heads/$RAMA" || bloquear "no se pudo subir la rama"
PR="$(gh pr create -R "$REPO" --base "$BASE" --head "$RAMA" \
  --title "$(head -n1 "$RUN/titulo.txt")" --body-file "$RUN/pr-final.md")" || bloquear "la rama está subida, pero no se pudo abrir el PR"
HECHO=1
gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null || di "no pude quitar factory:running de la #$N"
# El clon (cientos de MB con su venv) ya está en GitHub; el resto se queda como registro.
rm -rf "$RUN/src" "$RUN/tmp"
# SECONDS y no duration_ms: ese campo solo cuenta el último tramo si hubo subagentes.
di "PR abierto en $((SECONDS / 60)) min; coste declarado: $(jq -r '.total_cost_usd // "?"' "$RUN/resultado.json") USD"
printf '%s\n' "$PR"
