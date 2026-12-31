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
# Si la máquina mata al agente antes de tiempo (falta de memoria), también vuelve.
#
# Fallos puntuales de GitHub: reservar la issue, subir la rama, abrir el PR y bloquear se
# intentan tres veces, y antes de abrir un PR mira si la rama ya lo tiene. Si no se puede
# reservar sale con 2 sin bloquear ni comentar, y esa issue pasa 6 h al final de la cola.
# Si no se puede publicar, la bloquea con la orden para terminar a mano.
#
# Al abrir un PR deja en la carpeta de la corrida pr.json (url, sha entregado e issue), con lo
# que `factory estado` cuenta cuántos se mergearon sin tocar.
#
# Si la rama factory/issue-N ya existe sin PR abierto, la issue se bloquea y la cola
# sigue; con --issue es un error de uso y no se toca.
#
# Antes de subir la rama, sus commits enteros y el texto del PR pasan por `exo secrets`:
# un hallazgo la bloquea con un motivo fijo y sin informe.
#
# Opciones: una issue con factory:options y el plan que congeló `factory opciones` (o lanzada
# con --issue y con plan) se construye de otra manera. Cada corrida construye UNA opción, la
# primera del plan sin anotar, en la rama factory/issue-N-opt-<id>, y abre su PR en borrador.
# Lo que mide el script (diff, supresiones, coste, minutos y la salida de FACTORY_CHECK_CMD)
# queda en $FACTORY_STATE/opciones/<owner-repo>-N/<id>.json. Una opción que falla se anota y no
# bloquea la issue ni la comenta; un error del agente o una señal no anotan nada y se repite.
# Si la rama no sube o el borrador no se abre, la opción queda en <id>.pendiente.json y el juego
# se para con salida 2: el arranque siguiente solo termina de publicar, sin construir otra vez.
# Un borrador propio abierto y sin anotar se anota desde lo que dice GitHub.
# Con todas anotadas sale UNA tabla en la issue; si el comentario falla, lo repite el arranque
# siguiente antes de elegir. Sin ningún PR, la issue pasa a factory:blocked con la tabla.
# Orden: un juego empezado, luego la cola firmada, luego un juego nuevo; no empieza otro juego
# mientras haya borradores de otra issue u otro juego a medias. El tope de PRs cuenta issues.
#
# Entorno: FACTORY_STATE (~/.local/state/exo-factory), FACTORY_WIP (3 PRs
#   abiertos), FACTORY_TIMEOUT (90m), FACTORY_BUDGET_USD (20), FACTORY_MODEL (opus),
#   FACTORY_ADB_PORT (5137; el 5037 se rechaza), FACTORY_NET_TIMEOUT (10m, el límite de
#   cada llamada a gh o git por la red), FACTORY_RETRY_WAIT (10 s antes del segundo intento,
#   el doble antes del tercero).
#   FACTORY_CHECK_CMD: la comprobación de una opción. Corre con bash en el clon, en la jaula del
#   agente y con la rama ya leída: lo que ensucie no se publica y su fallo no bloquea. Sin
#   ella la tabla dice «no medido».
#   FACTORY_SIN_PUBLICAR=1: ensayo. De gh solo pasan las lecturas y la rama no se sube: lo no
#   hecho queda en gh-no-hecho.log de la corrida, la rama en refs/opciones/ del espejo y la
#   tabla en tabla.md. Solo con --issue y con un FACTORY_STATE aparte, nuevo o de otro ensayo:
#   lo marca con el fichero ENSAYO, y una corrida real no entra en un estado marcado.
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
[[ "${FACTORY_RETRY_WAIT:-10}" =~ ^(0|[1-9][0-9]*)$ ]] || fin "FACTORY_RETRY_WAIT pide segundos enteros"
MARCA='<!-- exo-factory -->' # primera línea de todo comentario de la fábrica: sale con la cuenta del dueño
# Ensayo y real no comparten estado: lo que anota un ensayo («PRs» que no existen) no puede llegar a una corrida real.
# Y un ensayo no coge de la cola: la etiqueta no cambia en GitHub y reconstruiría la misma issue en cada arranque.
if [ "${FACTORY_SIN_PUBLICAR:-}" = 1 ]; then
  [ -n "$ISSUE" ] || fin "el ensayo se lanza con --issue N, no desde la cola"
  [ -n "${FACTORY_STATE:-}" ] || fin "el ensayo pide un FACTORY_STATE aparte, nuevo o de otro ensayo"
  [ -e "$ESTADO/ENSAYO" ] || [ -z "$(ls -A "$ESTADO" 2>/dev/null)" ] || fin "$ESTADO ya tiene estado de verdad: el ensayo pide una carpeta nueva"
  { mkdir -p "$ESTADO" && touch "$ESTADO/ENSAYO"; } || fin "no puedo escribir en $ESTADO"
elif [ -e "$ESTADO/ENSAYO" ]; then fin "$ESTADO es de un ensayo (FACTORY_SIN_PUBLICAR=1): usa otro FACTORY_STATE o bórralo"; fi
mkdir -p "$ESTADO/$OWNER" "$ESTADO/runs" || fin "no puedo escribir en $ESTADO"
# Una llamada de red colgada pararía la cola. --foreground para que Ctrl-C le siga llegando; sin
# el fd 9, porque al vencer solo muere la orden y un nieto suyo se quedaría con el lock. Donde el
# script ignora las señales, sin --foreground: `timeout` pone sus propios manejadores y Ctrl-C mataría a gh.
# El KILL va pronto: el `timeout` de uutils 0.10 (Ubuntu 26.04) sí se lo hereda a gh, que ahí no atiende el TERM.
limite() {
  local f=(--foreground)
  [ "$(trap -p INT)" != "trap -- '' SIGINT" ] || f=()
  timeout "${f[@]}" --kill-after=2s "${FACTORY_NET_TIMEOUT:-10m}" "$@" 9>&-
}
# Ensayo (FACTORY_SIN_PUBLICAR=1): de gh solo pasan las lecturas; lo demás se apunta y no se hace.
NO_HECHO="$ESTADO/gh-no-hecho.log"
gh() {
  case "${FACTORY_SIN_PUBLICAR:-} ${1:-} ${2:-}" in
    "1 pr list"|"1 issue list"|"1 issue view"|"1 repo view") limite gh "$@" ;;
    "1 "*) printf 'gh %s\n' "$*" >> "$NO_HECHO" ;;
    *) limite gh "$@" ;;
  esac
}
# reintenta <orden...>: hasta tres veces. Lo que agotó el límite de red no se repite: serían horas con el lock.
reintenta() {
  local i rc
  for i in 1 2 3; do
    "$@" && return 0; rc=$?
    [ "$i" -lt 3 ] && [ "$rc" -ne 124 ] && [ "$rc" -ne 137 ] || return "$rc"
    di "falló el intento $i de 3 ($1 ${2:-}): repito"
    sleep "$((i * ${FACTORY_RETRY_WAIT:-10}))"
  done
}

# Una sola a la vez en la máquina: comparten el límite de uso de la cuenta.
exec 9>"$ESTADO/lock"
flock -n 9 || fin "ya hay otra en marcha; no hago nada" 4
[ "${FACTORY_SIN_PUBLICAR:-}" != 1 ] || di "ensayo: no escribo en GitHub ni subo ramas; lo que haría queda en gh-no-hecho.log"

# ── Selección ────────────────────────────────────────────────────────────────
PRS="$(gh pr list -R "$REPO" --state open -L 200 --json number,headRefName,headRefOid,url,isCrossRepository,closingIssuesReferences)" \
  || fin "gh no pudo leer los PRs de $REPO"
ABIERTAS="$(gh issue list -R "$REPO" --state open -L 500 --json number,title,body,author,labels,createdAt)" \
  || fin "gh no pudo leer las issues de $REPO"

# Estados imposibles: con el lock libre nadie está trabajando, así que un
# `running` es de una corrida muerta; y ready+blocked no tiene salida sola.
jq -r '.[] | (.labels | map(.name)) as $l
  | if ($l | index("factory:running")) and ($l | index("factory:ready") | not) then
      "la #\(.number) sigue en factory:running sin nadie trabajando: quítale la etiqueta para repetirla"
    elif ($l | index("factory:ready")) and (($l | index("factory:blocked")) or ($l | index("factory:resolved"))) then
      "la #\(.number) está a la vez en factory:ready y factory:blocked o factory:resolved y no se cogerá nunca: quita una de las dos"
    else empty end' <<<"$ABIERTAS" | while IFS= read -r aviso; do di "$aviso"; done

# ── Opciones ─────────────────────────────────────────────────────────────────
# Todo el estado de un juego está en su carpeta: plan.json, un <id>.json por opción anotada
# (entero o ausente: sale con mv) y la marca de la tabla publicada.
OPC_BASE="$ESTADO/opciones/${REPO//\//-}"
PUBLICADA=tabla.publicada; [ "${FACTORY_SIN_PUBLICAR:-}" != 1 ] || PUBLICADA=tabla.sin-publicar
falta() { # falta <dir>: la primera opción del plan sin anotar; nada si están todas. Falla si el plan no se entiende
  local id ids
  ids="$(jq -r '.opciones[].id' "$1/plan.json" 2>/dev/null | tr -d '\r')" && [ -n "$ids" ] || return 1
  for id in $ids; do
    [[ "$id" =~ ^[a-c]$ ]] || return 1
    [ -s "$1/$id.json" ] || { printf '%s' "$id"; return 0; }
  done
}
por_publicar() { local f; [ ! -e "$1/$PUBLICADA" ] && f="$(falta "$1")" && [ -z "$f" ]; } # todas anotadas y la tabla sin salir
# tabla <n>: con todas las opciones anotadas y sin publicar aún, UNA tabla en la issue, hecha solo
# con el plan y los <id>.json. Si el comentario falla no queda marcada y se repite al arrancar.
# Lo que escribió el triaje (pregunta, título, renuncia) y los motivos se publican: sin controles, sin el home de esta
# máquina y con las @menciones como código, que GitHub avisaría a quien se llame así.
# shellcheck disable=SC2016 # es jq: $h es suyo
PUBLICA='def publica($h): tostring | gsub("[[:cntrl:]]+"; " ") | split($h) | join("~") | gsub("(?<!`)@(?<u>[A-Za-z0-9-]+)"; "`@\(.u)`");'
tabla() {
  local n="$1" d="$OPC_BASE-$1" f=() cuerpo texto
  por_publicar "$d" || return 0
  trap '' INT TERM HUP # con el comentario hecho y sin marcar, saldría una segunda tabla
  cuerpo="$d/revisar/tabla.md"
  mapfile -t f < <(jq -r --arg d "$d" '.opciones[] | "\($d)/\(.id).json"' "$d/plan.json" | tr -d '\r')
  rm -rf "$d/revisar"
  if ! { mkdir -p "$d/revisar" && jq -rs --arg m "$MARCA" --arg h "$HOME" --slurpfile p "$d/plan.json" "$PUBLICA"'
      def celda: publica($h) | gsub("\\|"; "\\|");
      $p[0] as $p | . as $r
      | $m, "## Opciones para decidir: \($p.pregunta | celda)", "",
        "| | Opción | PR | Comprobación | Diff | Supresiones | Coste | Tiempo | Renuncia (según el triaje) |", "|---|---|---|---|---|---|---|---|---|",
        (range($p.opciones | length) as $i | $p.opciones[$i] as $o | $r[$i]
         | "| \($o.id | ascii_upcase) | \($o.titulo | celda) | "
           + (if .estado == "pr" then "\(.pr) | \(if .comprobacion == null then "no medido: mira la CI del PR" elif .comprobacion == 0 then "pasa" else "falla (\(.comprobacion))" end) | \(.diff) | \(.supresiones // "no se pudo contar")"
              else "no construida: \(.motivo // "sin motivo" | celda) | — | — | —" end)
           + " | \(if .coste == null then "no declarado" else "\(.coste * 100 | round / 100) USD" end) | \(.minutos // "?") min | \($o.renuncia | celda) |"),
        "", (if any($r[]; .estado == "pr") then "Decidir es mergear uno. Al cerrarse esta issue la fábrica cierra los demás; para ninguna, cierra la issue."
             else "Ninguna opción llegó a PR: la issue queda en factory:blocked. Contesta en ella." end)' "${f[@]}" \
      | sed 's/allow-secret/allow_secret/g' > "$cuerpo"; }; then
    di "no pude componer la tabla de la #$n con lo que hay en $d"; return 1
  fi
  # Los títulos y los motivos los escribió un modelo: misma búsqueda que el comentario de una bloqueada.
  { exo secrets --kb "$d/revisar" >/dev/null 2>&1 && ! grep -qiE '(store|key)Password[^[:alnum:]]*[=:]' "$cuerpo"; } \
    || printf '%s\n## Opciones para decidir\n\nLa tabla no se publica porque no pasó la búsqueda de secretos, o no se pudo hacer: lo medido está en la carpeta de opciones de la fábrica.\n' "$MARCA" > "$cuerpo"
  # GitHub corta en 65536 caracteres. Después de buscar secretos: recortar antes podría partir uno.
  texto="$(cat "$cuerpo")"
  [ "${#texto}" -le 60000 ] || printf '%s\n\n… recortada: el resto está en la carpeta de opciones de la fábrica.' "${texto:0:60000}" > "$cuerpo"
  if ! { mv "$cuerpo" "$d/tabla.md" && rmdir "$d/revisar"; }; then di "no pude guardar la tabla de la #$n en $d"; return 1; fi
  gh issue comment "$n" -R "$REPO" --body-file "$d/tabla.md" >/dev/null \
    || { di "no pude publicar la tabla de la #$n: se repite en el próximo arranque"; return 1; }
  touch "$d/$PUBLICADA"
  di "tabla de opciones de la #$n publicada"
  jq -es 'any(.[]; .estado == "pr")' "${f[@]}" >/dev/null \
    || gh issue edit "$n" -R "$REPO" --remove-label factory:options --add-label factory:blocked >/dev/null \
    || di "además no pude pasar la #$n a factory:blocked"
}
anotar() { # anotar <pr|fallida|pendiente> <url del PR | motivo> [sha]: deja el fichero entero, o no lo deja
  local sha="${3:-}" diff="" supr=null min="$((SECONDS / 60))" dest="$OPC_DIR/$OPT.json"
  [ "$1" != pendiente ] || dest="$OPC_DIR/$OPT.pendiente.json"
  [ -z "$sha" ] || min=null # un borrador que se retoma: esta corrida no lo construyó
  if [ "$1" != fallida ]; then
    [ -n "$sha" ] || sha="$(git -C "$ESPEJO" rev-parse -q --verify "refs/heads/$RAMA")" || return 1
    git -C "$ESPEJO" cat-file -e "$sha^{commit}" 2>/dev/null || return 1 # sin el commit no hay nada que medir
    diff="$(git -C "$ESPEJO" diff --numstat "$BASE_SHA...$sha" | awk '{ a += $1; d += $2 } END { printf "+%d −%d en %d fichero%s", a, d, NR, NR == 1 ? "" : "s" }')"
    # La misma cuenta que `factory estado`; null si el script de supresiones no pudo mirar.
    supr="$(jq -Rs 'if startswith("## Supresiones y") then split("\n## Capturas")[0] | split("\n")
      | map(if startswith("- `") then 1 elif startswith("- … y ") then (capture("y (?<k>[0-9]+)").k | tonumber) else empty end) | add // 0 else null end' <<<"${SUPRESIONES:-}")"
  fi
  jq -n --arg e "$1" --arg t "$2" --arg sha "$sha" --arg diff "$diff" --argjson supr "${supr:-null}" --argjson min "$min" --argjson check "${COMPROBACION:-null}" \
    --arg coste "$(jq -r '.total_cost_usd // empty' "${RUN:-}/resultado.json" 2>/dev/null)" --arg titulo "${TITULO_PR:-}" --arg cuerpo "${RUN:-}/pr-final.md" \
    '{estado: $e, pr: (if $e == "pr" then $t else null end), motivo: (if $e == "pr" then null else $t end), sha: $sha, diff: $diff, supresiones: $supr,
      coste: ($coste | tonumber? // null), minutos: $min, comprobacion: $check} + (if $e == "pendiente" then {titulo: $titulo, cuerpo: $cuerpo} else {} end)' > "$dest.nuevo" \
    && mv "$dest.nuevo" "$dest"
}
# Una tabla que se quedó sin publicar va antes que construir nada.
CON_OPCIONES="$(jq -r --arg n "$ISSUE" '.[] | select((.labels | any(.name == "factory:options")) or (.number | tostring) == $n) | .number' <<<"$ABIERTAS" | tr -d '\r')" \
  || fin "no entiendo lo que gh dice de las issues de $REPO"
if [ "$DRY" -eq 0 ]; then
  for n in $CON_OPCIONES; do
    por_publicar "$OPC_BASE-$n" || continue
    tabla "$n" || fin "la tabla de la #$n sigue sin publicar" 2
    exit 0
  done
fi
# Por issue de opciones: null sin carpeta; si no, qué opción le falta y si ya empezó (algo anotado o pendiente). Una carpeta
# con un plan que no se entiende para el repo: construirla como una issue normal sería peor.
OPC="$(for n in $CON_OPCIONES; do
  d="$OPC_BASE-$n"
  [ -e "$d" ] || { jq -n --arg n "$n" '{($n): null}'; continue; }
  [ "$DRY" -ne 0 ] || rm -f "$d/cerrada" # está abierta: si la recogieron, fue antes de reabrirla
  id="$(falta "$d")" || exit 1
  jq -n --arg n "$n" --arg f "$id" --argjson e "$(compgen -G "$d/[a-c]*.json" >/dev/null && echo true || echo false)" '{($n): {falta: $f, empezada: $e}}'
done | jq -sc 'add // {}')" || fin "hay un plan de opciones que no se entiende en $ESTADO/opciones: arréglalo o borra su carpeta"

# Un juego de opciones ocupa un hueco, tenga uno o tres borradores.
en_cola="$(jq '[.[] | select(.isCrossRepository | not) | .headRefName | select(startswith("factory/issue-")) | sub("-opt-[a-c]$"; "")] | unique | length' <<<"$PRS")"

# Una issue que no se pudo reservar va la última durante 6 h: elegida siempre la primera, taparía a las de detrás.
RESERVAS="$ESTADO/reservas/${REPO//\//-}" # una línea «issue epoch» por fallo
FALLOS="$(jq -Rn '[inputs | split(" ") | {key: .[0], value: (.[1] | tonumber?)} | select(.value > now - 21600)] | from_entries' "$RESERVAS" 2>/dev/null)" || FALLOS='{}'
ELEGIDA="$(jq -c --arg o "$OWNER" --arg n "$ISSUE" --argjson prs "$PRS" --argjson opc "$OPC" --argjson fallos "$FALLOS" '
  ([$prs[] | .closingIssuesReferences[]?.number]
   + [$prs[] | .headRefName | capture("^factory/issue-(?<n>[0-9]+)$")? | .n | tonumber]) as $con_pr
  | [$prs[] | .headRefName | select(test("^factory/issue-[0-9]+-opt-"))] as $borradores
  | [.[] | (.labels | map(.name)) as $l | (.number | tostring) as $x | $opc[$x] as $p
     # De opciones: lleva la etiqueta, o tiene plan y la piden con --issue. Con etiqueta y sin plan no se construye.
     | (($l | index("factory:options")) != null or $p != null) as $es
     # Empezado: tiene algo anotado, o un borrador suyo abierto que no llegó a anotarse.
     | ($es and (($p.empezada // false) or any($borradores[]; startswith("factory/issue-\($x)-opt-")))) as $emp
     | select(if $n != "" then .number == ($n | tonumber) else ($l | index("factory:ready")) or $es end)
     | . + {opcion: (if $es then $p.falta else null end), empezada: $emp,
            pega: (if (.author.login | ascii_downcase) != ($o | ascii_downcase) then "la escribió \(.author.login), no el dueño del repo"
                   elif $es and $p == null then "lleva factory:options sin plan: pásale «factory opciones»"
                   elif $es and $p.falta == "" then "sus opciones ya están construidas: se decide mergeando una"
                   elif ($es | not) and (.number as $x | $con_pr | index($x)) then "ya tiene un PR abierto"
                   elif ($l | index("factory:blocked")) then "está en factory:blocked"
                   elif ($l | index("factory:resolved")) then "está en factory:resolved"
                   # Con ready además es una reserva a medias: el agente no llegó a arrancar.
                   elif ($l | index("factory:running")) and ($l | index("factory:ready") | not) then "está en factory:running"
                   elif $es and ($emp | not) and any($borradores[]; startswith("factory/issue-\($x)-opt-") | not) then "ya hay otra issue de opciones con borradores abiertos: decide esa primero"
                   elif $es and ($emp | not) and any($opc | to_entries[]; .key != $x and .value.empezada == true and .value.falta != "") then "ya hay otro juego de opciones a medias: acaba ese primero"
                   else null end)}]
  | sort_by(.createdAt) | sort_by(if .empezada then 0 elif .opcion == null then 1 else 2 end)
  | sort_by($fallos[.number | tostring] // 0)' <<<"$ABIERTAS")" || fin "no pude elegir la issue"
jq -r '.[] | select(.pega) | "salto la #\(.number): \(.pega)"' <<<"$ELEGIDA" | while IFS= read -r l; do di "$l"; done
# Lanzada con --issue y con el juego ya entero no es un error de uso: no queda nada que lanzar.
CONSTRUIDAS="$(jq -r --arg n "$ISSUE" 'any(.[]; (.number | tostring) == $n and ((.pega // "") | startswith("sus opciones ya están construidas")))' <<<"$ELEGIDA")"
# Seguir un juego empezado no espera al tope: sus borradores ya ocupan el hueco.
LLENO=false; [ "$en_cola" -lt "$WIP" ] || LLENO=true
ELEGIDA="$(jq -c --argjson lleno "$LLENO" '[.[] | select((.pega | not) and (.empezada or ($lleno | not)))][0] // empty' <<<"$ELEGIDA")"
[ "$LLENO" = false ] || [ -n "$ELEGIDA" ] \
  || fin "ya hay $en_cola issues con PRs de la fábrica sin mergear (límite $WIP): revísalos primero" 4
if [ -z "$ELEGIDA" ]; then
  [ "$CONSTRUIDAS" != true ] || fin "la #$ISSUE no tiene nada que lanzar" 4
  [ -z "$ISSUE" ] || fin "la #$ISSUE no se puede lanzar (o no está abierta)"
  fin "no hay issues listas en $REPO" 4
fi
N="$(jq -r .number <<<"$ELEGIDA")"
FIRMADA="$(jq -r '.labels | map(.name) | index("factory:ready") != null' <<<"$ELEGIDA")"
TITULO="$(jq -r .title <<<"$ELEGIDA")"
OPT="$(jq -r '.opcion // empty' <<<"$ELEGIDA")"; OPC_DIR="$OPC_BASE-$N"
di "elegida la #$N${OPT:+, opción $OPT}: $TITULO"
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
"$(dirname "$0")/factory-espejo.sh" "$URL" "$ESPEJO" "$BASE" 9>&- || fin "no pude clonar o actualizar $REPO"
BASE_SHA="$(git -C "$ESPEJO" rev-parse --verify -q "refs/remotes/origin/$BASE")" || fin "no existe origin/$BASE"
RAMA="factory/issue-$N${OPT:+-opt-$OPT}"
# Una opción a medio publicar no se construye otra vez: o su borrador está abierto y solo faltó anotarlo (la corrida murió
# en medio), o quedó pendiente porque la rama no subió o el PR no se abrió. La rama subida solo vale si sigue en el commit anotado.
if [ -n "$OPT" ]; then
  PEND="$OPC_DIR/$OPT.pendiente.json"
  SHA_P="$(jq -r '.sha // empty' "$PEND" 2>/dev/null | tr -d '\r')"
  REMOTA="$(git -C "$ESPEJO" rev-parse -q --verify "refs/remotes/origin/$RAMA")" || REMOTA=""
  YA="$(jq -r --arg h "$RAMA" '[.[] | select((.isCrossRepository | not) and .headRefName == $h)][0] | select(. != null) | "\(.headRefOid) \(.url)"' <<<"$PRS" | tr -d '\r')"
  if [ -z "$YA" ] && [ -n "$SHA_P" ] && [ "${REMOTA:-$SHA_P}" = "$SHA_P" ]; then
    [ -n "$REMOTA" ] || limite git -C "$ESPEJO" push -q origin "$SHA_P:refs/heads/$RAMA" \
      || fin "la opción $OPT de la #$N está construida, pero sigue sin poder subirse su rama: se reintenta en el próximo arranque" 2
    YA="$SHA_P $(gh pr create -R "$REPO" --base "$BASE" --head "$RAMA" --draft --title "$(jq -r .titulo "$PEND")" --body-file "$(jq -r .cuerpo "$PEND")")" \
      || fin "la opción $OPT de la #$N está construida y subida, pero no se pudo abrir su PR en borrador: se reintenta en el próximo arranque" 2
  fi
  if [ -n "$YA" ]; then
    if [ "$SHA_P" = "${YA%% *}" ]; then
      jq --arg pr "${YA#* }" '.estado = "pr" | .pr = $pr | .motivo = null | del(.titulo, .cuerpo)' "$PEND" > "$OPC_DIR/$OPT.json.nuevo" && mv "$OPC_DIR/$OPT.json.nuevo" "$OPC_DIR/$OPT.json"
    else anotar pr "${YA#* }" "${YA%% *}"; fi || fin "el borrador de la opción $OPT de la #$N está abierto (${YA#* }), pero no pude anotarlo en $OPC_DIR"
    rm -f "$PEND"; git -C "$ESPEJO" update-ref -d "refs/opciones/${RAMA#factory/}" 2>/dev/null
    di "retomada la opción $OPT de la #$N sin construirla otra vez: ${YA#* }"
    tabla "$N"; exit 0
  fi
fi
RAMA_VIVA=""
if git -C "$ESPEJO" show-ref -q --verify "refs/remotes/origin/$RAMA"; then
  RAMA_VIVA="la rama $RAMA ya existe en GitHub sin PR abierto: bórrala o ábrele PR antes de repetir"
  [ -z "$ISSUE" ] || fin "$RAMA_VIVA"
fi

RUN="$ESTADO/runs/${REPO//\//-}-$N${OPT:+-opt-$OPT}-$(date +%Y%m%d-%H%M%S)"
NO_HECHO="$RUN/gh-no-hecho.log"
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
  if [ -n "$OPT" ]; then # una opción que falla se anota: ni bloquea la issue ni la comenta, y sigue la siguiente
    local sale=1
    di "la opción $OPT de la #$N no se construyó: $1 (detalle en $RUN)"
    # Sin anotar se repetiría en cada tick: sale con 3, que hace saltar el fusible.
    anotar fallida "$(sin_rutas <<<"$1")" || { di "además no pude anotarla en $OPC_DIR"; sale=3; }
    gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null || di "además no pude quitar factory:running de la #$N"
    tabla "$N"
    exit "$sale"
  fi
  di "$eti la #$N: $1 (detalle en $RUN)"
  reintenta gh issue edit "$N" -R "$REPO" --remove-label factory:running --add-label "$eti" >/dev/null \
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
  reintenta gh issue comment "$N" -R "$REPO" --body-file "$cuerpo" >/dev/null \
    || di "además no pude comentar en la #$N: lo que iba a decir está en $cuerpo"
  exit 1
}
# En una opción, publicar a medias ni la quema ni la repite: queda pendiente, con lo medido y la rama guardada en el espejo;
# el juego se para (salida 2, que `factory estado` enseña en averías) y el arranque siguiente solo termina de publicar.
pendiente() { # pendiente <qué falló>
  HECHO=1
  if ! { git -C "$ESPEJO" update-ref "refs/opciones/${RAMA#factory/}" "refs/heads/$RAMA" && anotar pendiente "$1"; }; then bloquear "$1, y no se pudo dejar pendiente"; fi
  gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null || di "no pude quitar factory:running de la #$N"
  rm -rf "$RUN/src" "$RUN/tmp"
  fin "la opción $OPT de la #$N está construida, pero $1: se reintenta en el próximo arranque (detalle en $RUN)"
}
devolver() { # devolver <motivo> <salida>: la issue queda como estaba y sin comentario
  local queda="la issue vuelve a como estaba"
  HECHO=1
  # Primero ready: si solo entra esa, el arranque siguiente la coge. Al revés se perdería la firma sin verse.
  { [ "$FIRMADA" != true ] || reintenta gh issue edit "$N" -R "$REPO" --add-label factory:ready >/dev/null; } \
    && reintenta gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null \
    || queda="no pude devolverla: si sigue en factory:running sin factory:ready, quítale la etiqueta a mano"
  rm -rf "$RUN/src" "$RUN/tmp" # se repite desde cero, y cada clon son cientos de MB
  di "$1 (#$N); $queda (detalle en $RUN)"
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

# Sin reservar no se ha gastado nada: ni se bloquea la issue ni se anota la opción. En dos ediciones
# porque gh añade y quita etiquetas por separado, y a medias podría dejarla sin ninguna de las dos.
reservar() {
  gh issue edit "$N" -R "$REPO" --add-label factory:running >/dev/null \
    && gh issue edit "$N" -R "$REPO" --remove-label factory:ready >/dev/null
}
reintenta reservar || {
  mkdir -p "${RESERVAS%/*}" && printf '%s %s\n' "$N" "$(date +%s)" >> "$RESERVAS"
  devolver "no se pudo reservar la issue, no se ha gastado nada" 2
}
# Desde la cola se bloquea: saliendo con 2 se elegiría siempre la misma y las de detrás no saldrían nunca.
[ -z "$RAMA_VIVA" ] || { rm -rf "$RUN/src"; bloquear "$RAMA_VIVA"; }

# ── Construir ────────────────────────────────────────────────────────────────
ANDROID=""
[ -z "$(git -C "$SRC" ls-files '*AndroidManifest.xml')" ] || ANDROID='- Es un repo Android, y el móvil personal del dueño está conectado a esta máquina: no uses adb, emuladores ni Maestro, ni scripts que los llamen, aunque el CLAUDE.md los ofrezca. Comprueba con tests JVM y capturas de Roborazzi, y di en el PR qué falta por ver en un dispositivo.
- No tienes la clave de firma, y es a propósito: no la busques. Pasa a Gradle las mismas opciones que su CI (en bizkaia-now, -Pbizkaianow.keystoreProperties=/nonexistent).
- Regraba solo las capturas de referencia que el cambio obliga a cambiar, y di en el PR por qué cambia cada grupo.
'
SALIDA="Si pide una decisión de producto, o si tocarla exige" UNA_OPCION=""
if [ -n "$OPT" ]; then
  OPT_TITULO="$(jq -r --arg i "$OPT" --arg h "$HOME" "$PUBLICA"' .opciones[] | select(.id == $i) | .titulo | publica($h)' "$OPC_DIR/plan.json")"
  SALIDA="Si tocarla exige"
  UNA_OPCION="- La issue pide una decisión («$(jq -r .pregunta "$OPC_DIR/plan.json")») y su dueño quiere ver las opciones construidas antes de decidir. Construye solo la opción $OPT: $OPT_TITULO. Las demás las construyen otras corridas: ni las construyas ni las compares.
"
fi
cat > "$RUN/prompt.md" <<PROMPT
Usa el skill exo:factory, carril pequeño, para resolver la issue #$N de $REPO.
La issue está en $RUN/issue.md, con los comentarios de su dueño: pueden corregir o ampliar el cuerpo. Terreno: código existente.

Corres sin nadie delante: no preguntes, decide y deja el Ruling.

- Trabaja en este directorio y en la rama actual ($RAMA), que sale de $BASE. No cambies de rama ni crees worktrees fuera de aquí.
- No tienes credenciales de GitHub, y es a propósito: no hagas push, no abras el PR ni issues, y no busques credenciales. Eso lo hace quien te lanzó.
- La issue describe el día en que se escribió: reprodúcela primero. Si no queda nada vivo ni en el cuerpo ni en los comentarios, no cambies nada y escribe qué la arregló, en una frase, en $RUN/resuelta.txt. $SALIDA datos, servicios o secretos de producción, no cambies nada y escribe el motivo, en una frase, en $RUN/bloqueada.txt.
$UNA_OPCION- Si acabas sin PR, tu mensaje final se publica entero en la issue: ahí va el informe (caminos con pros y contras y tu recomendación, qué has corrido, qué has visto de paso), con las mismas reglas que el cuerpo del PR.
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
jaula() { # jaula <orden...>: en el clon y con el entorno vacío. La comparten el agente y la comprobación
  cd "$SRC" || return 1
  exec env -i HOME="$HOME" USER="${USER:-}" PATH="$PATH" LANG="${LANG:-C.UTF-8}" TERM=dumb \
    SHELL=/bin/bash TMPDIR="$RUN/tmp" GH_CONFIG_DIR="$RUN/gh-vacio" \
    GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND=false \
    ANDROID_ADB_SERVER_PORT="$ADB_PUERTO" ADB_MDNS=0 ADB_MDNS_AUTO_CONNECT=0 \
    MAESTRO_OPTS=--vetado-por-la-fabrica \
    GRADLE_OPTS=-Dorg.gradle.project.bizkaianow.keystoreProperties=/nonexistent "$@"
}
lanzar_agente() {
  jaula timeout --kill-after=60s "${FACTORY_TIMEOUT:-90m}" \
    claude -p --model "${FACTORY_MODEL:-opus}" --permission-mode auto --permission-prompts none \
      --strict-mcp-config --max-budget-usd "${FACTORY_BUDGET_USD:-20}" --add-dir "$RUN" \
      --settings '{"permissions":{"deny":["Read(~/.secrets.zsh)","Read(~/.config/gh/**)","Read(~/.ssh/**)","Read(~/.android/*.jks)","Read(~/.android/bizkaianow-keystore.properties)","Bash(*sesion.sh*)","Bash(*/e2e.sh*)","Bash(*e2e-*.sh*)","Bash(*geometria.sh*)","Bash(*entre-flujos.sh*)","Bash(*promo.sh*)","Bash(*scripts/measure/*.sh*)"]}}' \
      --output-format json < "$RUN/prompt.md" > "$RUN/resultado.json" 2> "$RUN/stderr.log" 9>&-
}
di "construyendo en $RUN"
printf '%s\n' "${FACTORY_BUDGET_USD:-20}" > "$RUN/presupuesto" # lo que cuenta si acaba sin declarar coste
parar_adb
T0=$SECONDS
lanzar_agente & AGENTE=$!
wait "$AGENTE"; rc=$?
AGENTE="" TARDO=$((SECONDS - T0))

# ── Comprobar ────────────────────────────────────────────────────────────────
motivo() { sed -z 's/[[:space:].]*$//' "$1"; }
[ ! -s "$RUN/bloqueada.txt" ] || bloquear "$(motivo "$RUN/bloqueada.txt")"
[ ! -s "$RUN/resuelta.txt" ] || bloquear "$(motivo "$RUN/resuelta.txt")" factory:resolved
# 137 es un SIGKILL: de `timeout --kill-after`, o de la máquina si aún quedaba tiempo.
TOPE="$(awk -v t="${FACTORY_TIMEOUT:-90m}" 'BEGIN { u = substr(t, length(t)); printf "%d", t * (u == "m" ? 60 : u == "h" ? 3600 : u == "d" ? 86400 : 1) }')"
if [ "$rc" -eq 124 ] || { [ "$rc" -eq 137 ] && [ "$TARDO" -ge "$TOPE" ]; }; then bloquear "se agotó el tiempo"; fi
[ "$(jq -r '.subtype? // empty' "$RUN/resultado.json" 2>/dev/null)" != error_max_budget_usd ] || bloquear "se agotó el presupuesto"
[ "$rc" -ne 137 ] || devolver "la máquina mató al agente a los $TARDO s (SIGKILL; ¿falta de memoria?)" 3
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

# La comprobación del dueño, solo en una opción. La rama ya está leída en el espejo: lo que ensucie
# aquí no se publica. Informa: su salida va a la tabla y no bloquea.
COMPROBACION=null
if [ -n "$OPT" ] && [ -n "${FACTORY_CHECK_CMD:-}" ]; then
  di "comprobando la opción $OPT"
  jaula timeout --kill-after=60s "${FACTORY_TIMEOUT:-90m}" bash -c "$FACTORY_CHECK_CMD" > "$RUN/comprobacion.log" 2>&1 < /dev/null 9>&- & AGENTE=$!
  wait "$AGENTE"; COMPROBACION=$?
  AGENTE=""
fi

# ── Publicar ─────────────────────────────────────────────────────────────────
# El agente a veces añade el pie igualmente: se quita para no repetirlo.
# Lo que el cambio apaga (noqa, skip, tests quitados) y las capturas que cambian lo dice un script, no el agente.
# Si el script falla se dice: un silencio se leería como «no hay ninguna».
SUPRESIONES="$("$(dirname "$0")/factory-supresiones.sh" "$ESPEJO" "$BASE_SHA" "$RAMA" 2> "$RUN/supresiones.err")" \
  || SUPRESIONES=$'## Supresiones, tests quitados y capturas\n\nNo se pudo comprobar (el motivo está en supresiones.err, en la carpeta de la corrida): mira el diff a mano.'
TITULO_PR="$(head -n1 "$RUN/titulo.txt")" CABECERA="" BORRADOR=()
if [ -n "$OPT" ]; then
  TITULO_PR="[#$N opción ${OPT^^}] $TITULO_PR"; BORRADOR=(--draft)
  CABECERA="> Opción ${OPT^^} de las construidas para decidir la #$N: $OPT_TITULO. Es un borrador: decidir es mergear uno, y la tabla con lo medido de cada opción está en la issue."$'\n\n'
fi
{ printf '%s' "$CABECERA"; sed "s#$HOME#~#g" "$RUN/pr.md" | grep -vE "^(Closes #$N|🤖 Generated with .*)\$"; printf '\n\n%s' "$SUPRESIONES"; printf '\n\nCloses #%s\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n' "$N"; } > "$RUN/pr-final.md"
# `exo secrets` solo lee .md. --text: un fichero que git dé por binario también se sube.
# -m: lo que cambie un merge. La marca allow-secret la podría haber puesto el agente.
if ! { mkdir -p "$RUN/publicar" && {
  git -C "$ESPEJO" log --format=%B "$BASE_SHA..$RAMA" \
    && git -C "$ESPEJO" log -p -m --text --no-color --no-ext-diff --no-textconv --format= "$BASE_SHA..$RAMA" | sed -n 's/^+//p' \
    && printf '%s\n' "$TITULO_PR" && cat "$RUN/pr-final.md"
} | sed 's/allow-secret/allow_secret/g' > "$RUN/publicar/todo.md" \
  && exo secrets --kb "$RUN/publicar" >/dev/null 2> "$RUN/secretos.err"; }; then
  bloquear "el cambio o el texto del PR no pasó la búsqueda de secretos, o no se pudo hacer: el detalle está en la carpeta de la corrida" sin-informe
fi
rm -rf "$RUN/publicar"
pr_abierto() { # la URL del PR abierto de esta rama; falla si no lo hay
  gh pr list -R "$REPO" --head "$RAMA" --state open --json url,headRefName,isCrossRepository \
    | jq -er --arg h "$RAMA" '[.[] | select((.isCrossRepository | not) and .headRefName == $h)][0].url // empty'
}
abrir_pr() { pr_abierto || gh pr create "$@"; } # el error de un intento puede llegar con el PR ya creado
# La orden para acabar a mano va en un comentario público: con el estado por su variable y no por su ruta.
# El título sale de su fichero, y la rama del espejo: la del clon podría traer un hook del agente.
# shellcheck disable=SC2016 # las variables son de quien pegue la orden
A_MANO='cd "${FACTORY_STATE:-$HOME/.local/state/exo-factory}/runs/'"${RUN##*/}"'" && gh pr create -R '"$REPO --base $BASE --head $RAMA"' --title "$(head -n1 titulo.txt)" --body-file pr-final.md && gh issue edit '"$N -R $REPO"' --remove-label factory:blocked'
# Desde aquí una señal ya no devuelve la issue: con la rama subida y sin PR, la
# siguiente corrida la bloquearía. Es menos de un minuto si la red contesta.
trap '' INT TERM HUP
if [ "${FACTORY_SIN_PUBLICAR:-}" = 1 ]; then
  # Ensayo: la rama se queda en el espejo, fuera de refs/heads (ahí `tanda` la daría por trabajo sin subir).
  git -C "$ESPEJO" update-ref "refs/opciones/${RAMA#factory/}" "refs/heads/$RAMA" || bloquear "no se pudo guardar la rama del ensayo"
elif ! reintenta limite git -C "$ESPEJO" push -q origin "refs/heads/$RAMA:refs/heads/$RAMA"; then
  [ -z "$OPT" ] || pendiente "no se pudo subir su rama"
  git -C "$ESPEJO" update-ref "refs/opciones/${RAMA#factory/}" "refs/heads/$RAMA" || bloquear "no se pudo subir la rama ni guardarla en el espejo"
  # shellcheck disable=SC2016 # ídem
  bloquear 'está construida, pero no se pudo subir la rama. Para subirla y abrir el PR (el cuerpo está en pr-final.md de la corrida): `git -C "${FACTORY_STATE:-$HOME/.local/state/exo-factory}/'"$REPO.git\" push origin refs/opciones/${RAMA#factory/}:refs/heads/$RAMA && $A_MANO"'`'
fi
PR="$(reintenta abrir_pr -R "$REPO" --base "$BASE" --head "$RAMA" "${BORRADOR[@]}" \
  --title "$TITULO_PR" --body-file "$RUN/pr-final.md")" || PR="$(pr_abierto)" || {
  [ -z "$OPT" ] || pendiente "no se pudo abrir su PR en borrador"
  bloquear "está construida y la rama subida, pero no se pudo abrir el PR. Para abrirlo (el cuerpo está en pr-final.md de la corrida): \`$A_MANO\`"
}
PR="${PR##*$'\n'}" # un intento fallido pudo imprimir la suya
[ -z "$PR" ] || jq -nc --arg u "$PR" --arg s "$(git -C "$ESPEJO" rev-parse "refs/heads/$RAMA")" --argjson n "$N" '{url: $u, sha: $s, issue: $n}' > "$RUN/pr.json" \
  || di "el PR está abierto, pero no pude anotarlo en $RUN/pr.json"
[ -n "$PR" ] || PR="sin publicar: refs/opciones/${RAMA#factory/} en el espejo"
[ -z "$OPT" ] || anotar pr "$PR" || di "el PR está abierto, pero no pude anotar la opción en $OPC_DIR"
HECHO=1
reintenta gh issue edit "$N" -R "$REPO" --remove-label factory:running >/dev/null || di "no pude quitar factory:running de la #$N"
# El clon (cientos de MB con su venv) ya está en GitHub; el resto se queda como registro.
rm -rf "$RUN/src" "$RUN/tmp"
# SECONDS y no duration_ms: ese campo solo cuenta el último tramo si hubo subagentes.
di "PR abierto en $((SECONDS / 60)) min; coste declarado: $(jq -r '.total_cost_usd // "?"' "$RUN/resultado.json") USD"
[ -z "$OPT" ] || tabla "$N"
printf '%s\n' "$PR"
