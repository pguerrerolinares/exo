#!/usr/bin/env bash
# La KB en una sesión cloud (contenedor efímero): `/document` lo llama antes del
# commit (`prepara`) y después (`sube`). Fuera de la nube no hace nada y sale con 3.
#
# Uso: kb-nube.sh prepara|sube <kb>
#
# `.git/hooks`, el historial completo y la rama no viajan con el clon, y no está
# documentado que lo que deje ahí el setup script sobreviva a la caché del
# entorno. Por eso se comprueban aquí, justo antes de usarlos.
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || exit 1
GATE="$AQUI/kb-precommit.sh"

di() { echo "kb-nube: $*" >&2; }
muere() { di "$*"; exit 1; }

[ $# -eq 2 ] || { di "uso: kb-nube.sh prepara|sube <kb>"; exit 2; }
ACCION="$1"
KB="$2"
[ "${CLAUDE_CODE_REMOTE:-}" = "true" ] || { di "no es una sesión cloud: nada que hacer"; exit 3; }
git -C "$KB" rev-parse --show-toplevel >/dev/null 2>&1 || muere "$KB no es un repo git"

# Respeta core.hooksPath; relativa a la raíz del repo si git la da relativa.
ruta_hook() { # <nombre del hook>
  local h
  h="$(git -C "$KB" rev-parse --git-path "hooks/$1")" || return 1
  case "$h" in /*) ;; *) h="$KB/$h" ;; esac
  printf '%s\n' "$h"
}

es_nuestro() {
  if [ -L "$1" ]; then
    [ "$(basename "$(readlink "$1")")" = "kb-precommit.sh" ]
  else
    grep -q 'kb-precommit\.sh' "$1" 2>/dev/null
  fi
}

gate_vivo() {
  local h
  h="$(ruta_hook pre-commit)" || return 1
  [ -x "$h" ] && es_nuestro "$h"
}

protegida() {
  case "$1" in ""|main|master) return 0 ;; esac
  [ "refs/remotes/origin/$1" = "$(git -C "$KB" symbolic-ref -q refs/remotes/origin/HEAD)" ]
}

# Red contra un `git push` a mano a la rama principal: sin protección de rama en GitHub
# (y la sesión sube con el usuario del dueño) nada más lo frena. No es una barrera:
# `--no-verify` se lo salta. Un pre-push ajeno se respeta, y se avisa.
instala_prepush() {
  local h marca='exo: pre-push de kb-nube.sh'
  h="$(ruta_hook pre-push)" || { di "aviso: no resuelvo la ruta del pre-push"; return; }
  if { [ -e "$h" ] || [ -L "$h" ]; } && ! grep -qF "$marca" "$h" 2>/dev/null; then
    di "aviso: ya hay un pre-push ajeno ($h); un push a mano a la principal no se frena"
    return
  fi
  if ! { printf '#!/usr/bin/env bash\n# %s\n' "$marca" && cat <<'HOOK'
principal="$(git symbolic-ref -q "refs/remotes/$1/HEAD")"
principal="${principal#"refs/remotes/$1/"}"
while read -r _ _ destino _; do
  case "$destino" in
    refs/heads/main|refs/heads/master|"refs/heads/${principal:-main}")
      echo "pre-push: BLOQUEADO, «${destino#refs/heads/}» es la rama principal de la KB; desde la nube sube la rama de la sesión con kb-nube.sh" >&2
      exit 1 ;;
  esac
done
exit 0
HOOK
  } >"$h" || ! chmod +x "$h"; then
    di "aviso: no pude escribir $h"
  fi
}

prepara() {
  local h rama
  h="$(ruta_hook pre-commit)" || muere "no resuelvo la ruta del pre-commit"
  if [ -e "$h" ] || [ -L "$h" ]; then
    es_nuestro "$h" || muere "ya hay un pre-commit que no es el gate de la KB: $h"
  fi
  if ! gate_vivo; then
    [ -x "$GATE" ] || muere "falta el gate: $GATE"
    if ! { mkdir -p "$(dirname "$h")" && rm -f "$h" \
      && printf '#!/usr/bin/env bash\n# Gate de la KB en una sesión cloud (kb-nube.sh).\nexec bash %q "$@"\n' "$GATE" >"$h" \
      && chmod +x "$h"; }; then
      muere "no puedo escribir $h"
    fi
    di "gate de pre-commit instalado"
  fi
  instala_prepush
  # Con historial shallow el trinquete se abstiene y sale con 0.
  if [ "$(git -C "$KB" rev-parse --is-shallow-repository)" = "true" ]; then
    git -C "$KB" fetch -q --unshallow origin >&2 \
      || di "aviso: no pude traer el historial completo; el trinquete se abstendrá"
  fi
  rama="$(git -C "$KB" branch --show-current)"
  if protegida "$rama"; then
    rama="claude/kb-$(date -u +%Y%m%d-%H%M%S)"
    git -C "$KB" switch -q -c "$rama" || muere "no pude crear la rama $rama"
    di "rama nueva: $rama"
  fi
  echo "$rama"
}

# Falla también si queda algo sin commitear (el gate rechazó la nota) o no hay nada
# nuevo: un 0 aquí significa que toda la KB del contenedor está en origin.
sube() {
  local rama nuevos pendientes remotos sha
  gate_vivo || muere "gate de pre-commit ausente o no ejecutable: push BLOQUEADO (corre antes «prepara» y revisa los commits hechos sin él)"
  rama="$(git -C "$KB" branch --show-current)"
  protegida "$rama" && muere "no subo a «${rama:-HEAD suelto}»: la KB se sube desde una rama de sesión"
  pendientes="$(git -C "$KB" -c core.quotePath=false status --porcelain)" \
    || muere "no puedo leer el estado de $KB"
  # Se pregunta a origin: un clon de una sola rama no guarda ref de las demás.
  remotos="$(git -C "$KB" ls-remote --heads origin)" || muere "no puedo leer las ramas de origin"
  nuevos="$(while read -r sha _; do
      if git -C "$KB" cat-file -e "$sha^{commit}" 2>/dev/null; then echo "^$sha"; fi
    done <<<"$remotos" | git -C "$KB" rev-list --count --stdin HEAD --not --remotes=origin)" \
    || muere "no puedo contar los commits nuevos"
  [ -z "$pendientes" ] || di "sin commitear:
$pendientes"
  [ "$nuevos" -gt 0 ] || muere "NADA SUBIDO: no hay commits nuevos en «$rama» (¿el gate rechazó el commit?)"
  git -C "$KB" push -q -u origin "HEAD:refs/heads/$rama" >&2 \
    || muere "push rechazado; los commits siguen SOLO en este contenedor"
  [ -z "$pendientes" ] \
    || muere "subidos los commits de «$rama», pero lo de arriba sigue SOLO en este contenedor"
  echo "$rama"
}

case "$ACCION" in
  prepara) prepara ;;
  sube) sube ;;
  *) di "acción desconocida: $ACCION"; exit 2 ;;
esac
