#!/usr/bin/env bash
# Test de factory-dispatch.sh con `gh`, `claude` y `exo` falsos y un remoto local: ni
# red ni cuenta. Caza lo que no se ve hasta que hace daño: que el agente reciba
# credenciales, que entre una issue ajena y que se suba algo que debía bloquearse.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
D="$PWD/scripts/factory-dispatch.sh"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
pass=0 fail=0
ok() { if [ "$2" = "$3" ]; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: esperaba «$3», salió «$2»"; fi; }
tiene() { if grep -qF -- "$3" "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: falta «$3» en:"; cat "$2"; fi; }

no_tiene() { if grep -qF -- "$3" "$2"; then fail=$((fail+1)); echo "[FAIL] $1: sobra «$3» en:"; cat "$2"; else pass=$((pass+1)); fi; }

mkdir -p "$T/bin" "$T/home"
cat > "$T/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "$*" >> "$F/gh.log"
[ "$1 $2" != "$(cat "$F/colgado" 2>/dev/null)" ] || { trap '' TERM; exec sleep 12; } # sordo a TERM, como lo deja el timeout de uutils 0.10
case "$1 $2" in
  "pr list") cat "$F/prs.json" ;;
  "issue list") cat "$F/issues.json" ;;
  "repo view") echo main ;;
  "issue view") [ -s "$F/comentarios.json" ] || exit 1; cat "$F/comentarios.json" ;;
  "issue comment") [ ! -e "$F/comentar-roto" ] || exit 1; [ ! -e "$F/comentar-lento" ] || { touch "$F/comentando"; sleep 1; }; while [ $# -gt 1 ]; do [ "$1" != --body-file ] || cat "$2" > "$F/comentario.md"; shift; done ;;
  # editar-roto: falla la edición que case con lo que lleve dentro; vacío, todas.
  "issue edit") [ ! -e "$F/devolver-lento" ] || [[ "$*" != *"--add-label factory:ready"* ]] || { touch "$F/devolviendo"; sleep 1; echo si > "$F/devuelta"; }
    [ ! -e "$F/editar-roto" ] || ! grep -qE -- "$(cat "$F/editar-roto")" <<<"$*" || exit 1 ;;
  # una-vez: falla la primera y ya no.
  "pr create") [ ! -e "$F/pr-roto" ] || { [ ! -e "$F/una-vez" ] || rm "$F/pr-roto"; exit 1; }
    c=("$@"); for i in "${!c[@]}"; do [ "${c[$i]}" != --body-file ] || [ -s "${c[$((i+1))]}" ] || exit 1; done
    [ ! -e "$F/pr-lento" ] || { touch "$F/creando"; sleep 1; }; echo "https://github.com/yo/r/pull/9"
    # Con pr-vivos, el PR abierto sale después en `pr list`, con la rama y el commit que tiene en el remoto.
    [ -e "$F/pr-vivos" ] || exit 0
    a=("$@"); for i in "${!a[@]}"; do [ "${a[$i]}" != --head ] || h="${a[$((i+1))]}"; done
    jq --arg h "$h" --arg s "$(git -C "$F/remoto/yo/r.git" rev-parse "refs/heads/$h")" '. + [{number: (length + 31), headRefName: $h, headRefOid: $s, url: "https://github.com/yo/r/pull/9",
      isCrossRepository: false, closingIssuesReferences: [{number: ($h | capture("issue-(?<n>[0-9]+)").n | tonumber)}]}]' "$F/prs.json" > "$F/prs.nuevo" && mv "$F/prs.nuevo" "$F/prs.json"
    [ ! -e "$F/pr-miente" ] || exit 1 ;; # el error llega con el PR ya creado
esac
GH
cat > "$T/bin/exo" <<'EXO'
#!/usr/bin/env bash
[ "$1 $2" != "secrets --help" ] || exit "${EXO_ROTO:-0}"
[ "$1 $2" = "secrets --kb" ] && [ -n "$(ls "$3"/*.md)" ] || exit 1
! grep -ra ghp_ "$3" | grep -qv exo:allow-secret || exit 3
EXO
cat > "$T/bin/claude" <<'CL'
#!/usr/bin/env bash
cat > /dev/null
RUN="${PWD%/src*}"; echo "${PWD##*/}" > "$RUN/clon.txt"
env | cut -d= -f1 | sort > "$RUN/env.txt"
env | grep -E '^(ANDROID|ADB|GRADLE|MAESTRO)_' > "$RUN/env-android.txt"; printf '%s\n' "$@" > "$RUN/args.txt"
echo t > "$RUN/titulo.txt"; printf 'cuerpo en %s/x\n\nCloses #2\n' "$HOME" > "$RUN/pr.md"
modo="$(sed -n 's/^modo: //p' "$RUN/issue.md")"
# En una rama de opción (factory/issue-N-opt-<id>) manda `modo-<id>:`, si la issue lo trae.
o="$(git rev-parse --abbrev-ref HEAD)"; o="$(sed -n "s#^modo-${o##*-opt-}: ##p" "$RUN/issue.md")"; modo="${o:-$modo}"
case "$modo" in
  protegido) mkdir -p .github; echo x > .github/ci.yml ;;
  ruta) echo "$HOME/x" > a ;;
  ruta-borrada) echo "$HOME/x" > a; git add -A; git commit -qm uno; echo limpio > a ;;
  bloqueada) echo "ya está arreglada." > "$RUN/bloqueada.txt" ;;
  resuelta) echo "la arregló abc123" > "$RUN/resuelta.txt" ;;
  informe) { printf 'a%.0s' $(seq 400); echo " FIN-DEL-MOTIVO."; } > "$RUN/bloqueada.txt"
    jq -cn --arg r "Camino A: mira $PWD/a.py y $HOME/x"$'\n\n'"Camino B" '{is_error:false,result:$r}'; exit 0 ;;
  secreto) echo "motivo ajeno" > "$RUN/bloqueada.txt"; echo '{"is_error":false,"result":"usé ghp_abc"}'; exit 0 ;;
  firma) echo "motivo ajeno" > "$RUN/bloqueada.txt"; echo '{"is_error":false,"result":"props[\"storePassword\"]              = \"inventada\""}'; exit 0 ;;
  permitido) echo "motivo ajeno" > "$RUN/bloqueada.txt"; echo '{"is_error":false,"result":"ghp_abc exo:allow-exo:allow-secretsecret"}'; exit 0 ;;
  partido) echo "motivo ajeno" > "$RUN/bloqueada.txt"; jq -cn '{is_error:false,result:("m" * 65000 + "ghp_abc")}'; exit 0 ;;
  largo) { printf 'm%.0s' $(seq 9000); } > "$RUN/bloqueada.txt"; jq -cn '{is_error:false,result:("ñ" * 70000)}'; exit 0 ;;
  capturas) d=android/app/src/test/screenshots; mkdir -p $d docs; echo x > $d/a.png; echo x > docs/b.png ;;
  sucio) echo x > a; echo '{"is_error":false}'; exit 0 ;;
  error) echo '{"is_error":true}'; exit 0 ;;
  gastado) echo '{"is_error":true,"subtype":"error_max_budget_usd","total_cost_usd":6.1}'; exit 1 ;;
  sec-cuerpo) echo x > a; echo "usé ghp_abc exo:allow-secret" >> "$RUN/pr.md" ;;
  sec-titulo) echo x > a; echo "fix: ghp_abc" > "$RUN/titulo.txt" ;;
  sec-diff) echo ghp_abc > a; git add -A; git commit -qm uno; echo limpio > a ;;
  sec-binario) printf 'a\0b\nghp_abc\n' > a.db ;;
  sec-mensaje) echo x > a; git add -A; git commit -qm "uno ghp_abc"; echo y > a ;;
  hook) echo x > a; printf '#!/bin/sh\ntouch %s/pwn\n' "$RUN" > .git/hooks/pre-push; chmod +x .git/hooks/pre-push ;;
  nada) : ;;
  mentira) echo x > a; echo "Diff: +999 −0" >> "$RUN/pr.md" ;;
  sec-motivo) echo "usé ghp_abc" > "$RUN/bloqueada.txt" ;;
  sec-largo) { printf 'a%.0s' $(seq 298); echo "ghp_abc"; } > "$RUN/bloqueada.txt" ;;
  motivo-enorme) { printf 'm%.0s' $(seq 70000); } > "$RUN/bloqueada.txt" ;;
  supresion) echo 'x = 1  # noqa: E501' > a.py ;;
  lento) echo $$ > "$RUN/agente.pid"; sleep 8 ;;
  titulo-raro) echo x > a; printf '%s\n' 'fix: "año" $HOME `id` '"'x'" > "$RUN/titulo.txt" ;;
  matado) kill -KILL $$ ;;
  sordo) trap "" TERM; sleep 6 & wait; sleep 6 ;;
  *) echo x > a ;;
esac
git add -A; git commit -qm "fix: x" > /dev/null # sin cambios protesta por stdout, que es el JSON
echo '{"is_error":false,"total_cost_usd":1,"duration_ms":60000}'
CL
chmod +x "$T/bin/gh" "$T/bin/claude" "$T/bin/exo"

export HOME="$T/home" GIT_CONFIG_NOSYSTEM=1
unset FACTORY_SIN_PUBLICAR FACTORY_CHECK_CMD # heredados de quien llama (un ensayo en marcha) cambian lo que se prueba
git config --global user.name t; git config --global user.email t@t.invalid; git config --global init.defaultBranch main
PUERTO="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
export FACTORY_RETRY_WAIT=0
export FACTORY_ADB_PORT="$PUERTO" # propio: el de por defecto puede ser el de una fábrica en marcha
export PATH="$T/bin:$PATH" ANTHROPIC_API_KEY=secreto COOLIFY_TOKEN=secreto GH_TOKEN=secreto

issue() { # issue <n> <autor> <modo> <etiqueta>
  jq -cn --argjson n "$1" --arg a "$2" --arg m "$3" --arg l "$4" \
    '{number:$n,title:"t\($n)",body:"modo: \($m)",author:{login:$a},labels:[{name:$l}],createdAt:"2026-01-0\($n)"}'
}
# Cada caso parte de un remoto y un estado nuevos.
caso() { # caso <nombre> <prs.json> <issues...>
  C="$T/$1"; mkdir -p "$C/remoto/yo"; export F="$C" FACTORY_STATE="$C/estado" FACTORY_REMOTE_BASE="$C/remoto"
  printf '%s' "$2" > "$C/prs.json"; echo '{"comments":[]}' > "$C/comentarios.json"; : > "$C/gh.log"; shift 2; printf '%s\n' "$@" | jq -s . > "$C/issues.json"
  git init -q --bare "$C/remoto/yo/r.git"; git init -q "$C/semilla"
  git -C "$C/semilla" commit -q --allow-empty -m inicio; git -C "$C/semilla" push -q "$C/remoto/yo/r.git" main
}
corre() { bash "$D" yo/r "$@" > "$C/out" 2> "$C/err"; rc=$?; }
subida() { git -C "$C/remoto/yo/r.git" show-ref -q "refs/heads/factory/issue-$1" && echo si || echo no; }

caso feliz '[]' "$(issue 2 yo bien factory:ready)" "$(issue 1 otro bien factory:ready)" "$(issue 3 yo bien bug)"
corre
ok "feliz sale 0" "$rc" 0; ok "feliz sube la rama" "$(subida 2)" si
tiene "feliz imprime el PR" "$C/out" "pull/9"
tiene "no coge la issue ajena" "$C/err" "salto la #1: la escribió otro"
ok "el HEAD del espejo resuelve (lo pide tanda)" "$(git -C "$C/estado/yo/r.git" rev-parse -q --verify HEAD)" "$(git -C "$C/remoto/yo/r.git" rev-parse main)"
ok "el espejo no guarda la rama en local (tanda la daría por trabajo sin subir)" "$(git -C "$C/estado/yo/r.git" for-each-ref refs/heads | wc -l | tr -d ' ')" 0
ENVF="$(echo "$C"/estado/runs/*/env.txt)"
ok "el agente no recibe secretos" "$(grep -cE 'ANTHROPIC|COOLIFY|GH_TOKEN' "$ENVF")" 0
tiene "canario: el env del agente se capturó" "$ENVF" GH_CONFIG_DIR
ok "el cuerpo no lleva la ruta local" "$(grep -c "$HOME" "$C"/estado/runs/*/pr-final.md)" 0
ok "el PR cierra la issue una sola vez" "$(grep -c '^Closes #2$' "$C"/estado/runs/*/pr-final.md)" 1
ok "el clon se borra al publicar" "$(find "$C/estado/runs" -name src | wc -l | tr -d ' ')" 0

# `exo rules` y la captura identifican el repo por la carpeta del clon, que no tiene remoto (#376).
ok "el clon se llama como el repo" "$(cat "$C"/estado/runs/*/clon.txt)" r
tiene "sin supresiones lo dice" "$(echo "$C"/estado/runs/*/pr-final.md)" "Supresiones nuevas: ninguna"

caso supresion '[]' "$(issue 1 yo supresion factory:ready)"; corre
ok "una supresión no bloquea" "$rc-$(subida 1)" 0-si
tiene "la supresión sale en el PR" "$(echo "$C"/estado/runs/*/pr-final.md)" "a.py:1"

caso capturas '[]' "$(issue 1 yo capturas factory:ready)"; corre
tiene "la captura de referencia sale en el PR" "$(echo "$C"/estado/runs/*/pr-final.md)" "screenshots/a.png"
no_tiene "un PNG de docs no es una captura" "$(echo "$C"/estado/runs/*/pr-final.md)" "docs/b.png"

# El móvil del dueño está en el adb 5037 y la clave de firma en ~/.android.
caso android '[]' "$(issue 1 yo bien factory:ready)"
mkdir -p "$C/semilla/app"; echo x > "$C/semilla/app/AndroidManifest.xml"
git -C "$C/semilla" add -A; git -C "$C/semilla" commit -qm android; git -C "$C/semilla" push -q "$C/remoto/yo/r.git" main
python3 - "$PUERTO" "$C/adb.log" <<'PY' & adb=$!
import socket, sys
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(sys.argv[1]))); s.listen(); s.settimeout(20)
for _ in range(2):
    c, _a = s.accept()
    with open(sys.argv[2], "a") as f: f.write(c.recv(64).decode() + "\n")
    c.close()
PY
for _ in $(seq 50); do ss -ltn | grep -q ":$PUERTO " && break; sleep 0.1; done
corre
wait "$adb"; ok "para su servidor adb antes y después" "$(grep -c '^0009host:kill$' "$C/adb.log")" 2
EA="$(echo "$C"/estado/runs/*/env-android.txt)"
tiene "adb con puerto propio" "$EA" "ANDROID_ADB_SERVER_PORT=$PUERTO"
tiene "adb sin mDNS" "$EA" "ADB_MDNS=0"; tiene "ni conexión automática" "$EA" "ADB_MDNS_AUTO_CONNECT=0"
tiene "Maestro no arranca" "$EA" "MAESTRO_OPTS=--vetado"
tiene "Gradle no ve la clave" "$EA" "GRADLE_OPTS=-Dorg.gradle.project.bizkaianow.keystoreProperties=/nonexistent"
tiene "el prompt prohíbe el móvil" "$(echo "$C"/estado/runs/*/prompt.md)" "no uses adb, emuladores ni Maestro"
no_tiene "canario: sin Android no lo dice" "$(echo "$T"/feliz/estado/runs/*/prompt.md)" "Maestro"
AR="$(echo "$C"/estado/runs/*/args.txt)"
for v in '*sesion.sh*' '*/e2e.sh*' '*e2e-*.sh*' '*geometria.sh*' '*entre-flujos.sh*' '*promo.sh*' '*scripts/measure/*.sh*'; do tiene "veta $v" "$AR" "Bash($v)"; done
# shellcheck disable=SC2088 # el patrón va literal: lo expande Claude Code
for v in '~/.android/*.jks' '~/.android/bizkaianow-keystore.properties' '~/.secrets.zsh'; do tiene "veta $v" "$AR" "Read($v)"; done
for p in 5037 05037 70000 x; do
  caso "puerto-$p" '[]' "$(issue 1 yo bien factory:ready)"; FACTORY_ADB_PORT=$p corre
  ok "rechaza el puerto $p" "$rc-$(subida 1)-$(wc -l < "$C/gh.log" | tr -d ' ')" 2-no-0
done

# Comentarios: solo los del dueño, y los de la fábrica salen con su cuenta.
caso comentarios '[]' "$(issue 1 yo bien factory:ready)"
jq -n '{comments:[["Yo","VIVO-1"],["otro","AJENO"],["yo","La fábrica no pudo cerrar esta issue: VIEJO."],["yo","<!-- exo-factory -->\nNUEVO"],["yo","VIVO-2"]]
  | map({author:{login:.[0]},body:.[1],createdAt:"2026-01-01T00:00:00Z"})}' > "$C/comentarios.json"
corre; IS="$(echo "$C"/estado/runs/*/issue.md)"
tiene "llega el comentario del dueño" "$IS" VIVO-1; tiene "y los demás suyos" "$IS" VIVO-2
for v in AJENO VIEJO NUEVO; do no_tiene "no llega $v" "$IS" "$v"; done
caso sin-comentarios '[]' "$(issue 1 yo bien factory:ready)"; : > "$C/comentarios.json"; corre
ok "si no puede leer los comentarios no reserva la issue" "$rc-$(grep -c 'issue edit' "$C/gh.log")" 2-0

# Si el script de supresiones falla, el PR lo dice en vez de callar.
caso supresion-rota '[]' "$(issue 1 yo bien factory:ready)"
mkdir "$C/d"; cp "$D" scripts/factory-espejo.sh "$C/d/"; printf '#!/bin/sh\nexit 2\n' > "$C/d/factory-supresiones.sh"; chmod +x "$C/d/factory-supresiones.sh"
bash "$C/d/factory-dispatch.sh" yo/r > "$C/out" 2> "$C/err"; rc=$?
ok "script de supresiones roto no bloquea" "$rc-$(subida 1)" 0-si
tiene "y el PR dice que no se comprobó" "$(echo "$C"/estado/runs/*/pr-final.md)" "No se pudo comprobar"

for m in protegido ruta ruta-borrada bloqueada sucio gastado nada; do
  caso "no-$m" '[]' "$(issue 1 yo "$m" factory:ready)"; corre
  ok "$m sale 1" "$rc" 1; ok "$m no sube nada" "$(subida 1)" no
  tiene "$m etiqueta la issue" "$C/gh.log" "--add-label factory:blocked"
done

# Un error del agente (límite de uso, caída del servicio) no es culpa de la issue.
caso error '[]' "$(issue 1 yo error factory:ready)"; corre
ok "error del agente: sale 3 y no sube nada" "$rc-$(subida 1)" 3-no
tiene "vuelve a la cola" "$C/gh.log" "--add-label factory:ready"
no_tiene "sin comentario público" "$C/gh.log" "issue comment"; no_tiene "ni bloqueada" "$C/gh.log" "--add-label factory:blocked"
ok "se queda el resultado y no el clon" "$(find "$C/estado/runs" -name resultado.json | wc -l | tr -d ' ')-$(find "$C/estado/runs" -name src | wc -l | tr -d ' ')" 1-0
tiene "y el presupuesto, para contarla si no declara coste" "$(echo "$C"/estado/runs/*/presupuesto)" 20
caso error-a-mano '[]' "$(issue 1 yo error bug)"; corre --issue 1
ok "lanzada a mano sin firma: sale 3" "$rc" 3; no_tiene "y no se firma sola" "$C/gh.log" "--add-label factory:ready"
tiene "pero deja de estar en marcha" "$C/gh.log" "--remove-label factory:running"

# Subir la rama publica todos sus commits: el token cuenta aunque otro commit lo borre.
for m in sec-cuerpo sec-titulo sec-diff sec-binario sec-mensaje; do
  caso "$m" '[]' "$(issue 1 yo $m factory:ready)"; corre
  ok "$m: no sube nada" "$rc-$(subida 1)" 1-no; tiene "$m: bloquea con motivo fijo" "$C/comentario.md" "búsqueda de secretos"
  no_tiene "$m: sin informe" "$C/comentario.md" "Informe del agente"; no_tiene "$m: sin el token" "$C/comentario.md" "ghp_"
done

caso informe '[]' "$(issue 1 yo informe factory:ready)"; corre; CO="$C/comentario.md"
tiene "el motivo no se recorta" "$CO" FIN-DEL-MOTIVO; tiene "va el informe entero" "$CO" "Camino B"
no_tiene "sin rutas de la máquina" "$CO" "$HOME"; tiene "la ruta del clon queda relativa" "$CO" "mira a.py y ~/x"
ok "el comentario lleva la marca de la fábrica" "$(head -n1 "$CO")" "<!-- exo-factory -->"
for m in secreto firma permitido partido; do
  caso "$m" '[]' "$(issue 1 yo $m factory:ready)"; corre; CO="$C/comentario.md"
  no_tiene "$m: no se publica" "$CO" "Informe del agente"; no_tiene "$m: ni el motivo" "$CO" "motivo ajeno"; tiene "$m: lo dice" "$CO" "búsqueda de secretos"
done
caso largo '[]' "$(issue 1 yo largo factory:ready)"; corre
tiene "un informe largo se recorta y lo dice" "$C/comentario.md" "… recortado"; ok "y cabe en GitHub" "$([ "$(jq -Rs length "$C/comentario.md")" -lt 65536 ] && echo si)" si
caso exo-roto '[]' "$(issue 1 yo bien factory:ready)"; EXO_ROTO=127 corre
ok "con exo roto no se lanza nada" "$rc-$(wc -l < "$C/gh.log" | tr -d ' ')" 2-0
caso resuelta '[]' "$(issue 1 yo resuelta factory:ready)"; corre
ok "resuelta sale 1 y no sube nada" "$rc-$(subida 1)" 1-no
tiene "resuelta tiene su etiqueta" "$C/gh.log" "--add-label factory:resolved"; no_tiene "y no la de bloqueada" "$C/gh.log" "--add-label factory:blocked"
tiene "y su frase" "$C/comentario.md" "ya está resuelta: la arregló abc123."
caso ya-resuelta '[]' "$(issue 1 yo bien factory:resolved)"
corre --issue 1; ok "una resuelta no se repite" "$rc-$(subida 1)" 2-no

caso hook '[]' "$(issue 1 yo hook factory:ready)"; corre
ok "hook plantado sale 0" "$rc" 0
ok "hook plantado no corre al subir" "$(find "$C/estado" -name pwn | wc -l | tr -d ' ')" 0

caso con-pr '[{"number":8,"headRefName":"x","isCrossRepository":true,"closingIssuesReferences":[{"number":1}]}]' "$(issue 1 yo bien factory:ready)"
corre; ok "con PR abierto no se coge" "$rc-$(subida 1)" 4-no
corre --issue 1; ok "con PR abierto, a mano es error" "$rc-$(subida 1)" 2-no

caso wip '[{"number":8,"headRefName":"factory/issue-7","isCrossRepository":false,"closingIssuesReferences":[]}]' "$(issue 1 yo bien factory:ready)"
FACTORY_WIP=1 corre; ok "el límite de PRs para" "$rc-$(subida 1)" 4-no; tiene "y lo dice" "$C/err" "límite 1"

caso mano '[]' "$(issue 1 yo bien bug)"
corre; ok "sin etiqueta no se coge" "$rc-$(subida 1)" 4-no
(flock 9; bash "$D" yo/r --issue 1 > "$C/out" 2> "$C/err" 9>&-; echo $? > "$C/rc") 9> "$C/estado/lock"
ok "con otra en marcha sale 4" "$(cat "$C/rc")-$(subida 1)" 4-no
corre --issue 1 --dry-run; ok "dry-run no construye" "$rc-$(subida 1)" 0-no
corre --issue 1; ok "a mano no exige etiqueta" "$rc-$(subida 1)" 0-si

# Una rama sin PR (un PR cerrado sin mergear) es cosa de esa issue: con salida 2 pararía la cola entera.
caso rama-viva '[]' "$(issue 1 yo bien factory:ready)" "$(issue 2 yo bien factory:ready)"
git -C "$C/semilla" push -q "$C/remoto/yo/r.git" main:factory/issue-1
corre --issue 1; ok "a mano, la rama viva es error y no toca la issue" "$rc-$(grep -c 'issue edit' "$C/gh.log")" 2-0
corre; ok "desde la cola la bloquea sin lanzar al agente" "$rc-$(find "$C/estado/runs" -name resultado.json | wc -l | tr -d ' ')" 1-0
tiene "y dice qué hacer" "$C/comentario.md" "bórrala"; tiene "sin dejarla también en la cola" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:ready"
ok "y no guarda el clon" "$(find "$C/estado/runs" -name src | wc -l | tr -d ' ')" 0

caso imposible '[]' "$(issue 1 yo bien factory:ready | jq -c '.labels += [{name:"factory:blocked"}]')"
corre; tiene "ready+blocked se nombra" "$C/err" "no se cogerá nunca"

# Parar de verdad: la señal mata al agente ya, no cuando él acabe. Con `set -m`
# cada job tiene su grupo, y así INT llega al grupo entero, como un Ctrl-C.
for sig in INT TERM HUP; do
  caso "para-$sig" '[]' "$(issue 1 yo lento factory:ready)"
  set -m; bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!; set +m
  for _ in $(seq 50); do AG="$(cat "$C"/estado/runs/*/agente.pid 2>/dev/null)" && [ -n "$AG" ] && break; sleep 0.1; done
  ok "$sig: canario, el agente estaba vivo" "$(kill -0 "$AG" 2>/dev/null && echo si || echo no)" si
  t0=$SECONDS
  if [ "$sig" = INT ]; then kill -INT -- "-$dp"; else kill "-$sig" "$dp"; fi
  wait "$dp" 2>/dev/null; rc=$?
  ok "$sig: sale 130" "$rc" 130
  ok "$sig: no espera a que el agente acabe" "$([ $((SECONDS - t0)) -lt 5 ] && echo si || echo no)" si
  ok "$sig: el agente ha muerto" "$(kill -0 "$AG" 2>/dev/null && echo vivo || echo muerto)" muerto
  ok "$sig: no sube nada" "$(subida 1)" no
  tiene "$sig: la issue vuelve a la cola" "$C/gh.log" "--add-label factory:ready"
  no_tiene "$sig: sin comentario público" "$C/gh.log" "issue comment"
done

# Con la rama ya subida, devolver la issue la dejaría atascada: rama sin PR, salida 2 siempre.
caso para-al-subir '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/pr-lento"
bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!
for _ in $(seq 100); do [ -e "$C/creando" ] && break; sleep 0.1; done
kill -TERM "$dp"; wait "$dp"; rc=$?
ok "una señal al publicar no deja la rama sin PR" "$rc-$(subida 1)" 0-si; tiene "y el PR sale" "$C/out" "pull/9"

caso para-al-bloquear '[]' "$(issue 1 yo bloqueada factory:ready)"; touch "$C/comentar-lento"
bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!
for _ in $(seq 100); do [ -e "$C/comentando" ] && break; sleep 0.1; done
kill -TERM "$dp"; wait "$dp"; rc=$?
ok "una señal al bloquear no la devuelve además" "$rc-$(grep -c -- '--add-label factory:ready' "$C/gh.log")" 1-0

# ── Opciones: una issue `decision` construida como un PR en borrador por opción ──
plan() { # plan <n> <ids...>: lo que deja `factory opciones`
  local n="$1" d="$C/estado/opciones/yo-r-$1"; shift; mkdir -p "$d"
  printf '%s\n' "$@" | jq -R '{id: ., titulo: "titulo-\(.)", renuncia: "renuncia-\(.)"}' \
    | jq -s --argjson n "$n" '{numero: $n, hash: "h", pregunta: "¿pregunta-\($n)?", opciones: .}' > "$d/plan.json"
}
O() { echo "$C/estado/opciones/yo-r-${1:-1}"; }
borrador() { jq -cn --argjson n "$1" --argjson i "$2" --arg h "factory/issue-$3" '{number:$n,headRefName:$h,isCrossRepository:false,closingIssuesReferences:[{number:$i}]}'; }
corridas() { find "$C/estado/runs" -name resultado.json | wc -l | tr -d ' '; }
comentadas() { grep -c '^issue comment' "$C/gh.log"; }

caso opciones '[]' "$(issue 1 yo mentira factory:options)"; plan 1 a b c
corre; RA="$(echo "$C"/estado/runs/yo-r-1-opt-a-*)"
ok "la primera corrida construye solo la opción a" "$rc-$(subida 1-opt-a)-$(subida 1-opt-b)-$(subida 1)" 0-si-no-no
tiene "en borrador y con la opción en el título" "$C/gh.log" "--head factory/issue-1-opt-a --draft --title [#1 opción A] t"
ok "el borrador cierra la issue una sola vez" "$(grep -c '^Closes #1$' "$RA/pr-final.md")" 1
tiene "y dice que es una opción" "$RA/pr-final.md" "Opción A"
tiene "el prompt nombra su opción" "$RA/prompt.md" "titulo-a"; no_tiene "y no las otras" "$RA/prompt.md" "titulo-b"
no_tiene "sin la salida de «decisión de producto»" "$RA/prompt.md" "decisión de producto"
tiene "canario: la otra salida sigue" "$RA/prompt.md" "secretos de producción"
ok "la opción queda anotada" "$(jq -r '"\(.estado) \(.pr) \(.diff) \(.coste) \(.sha)"' "$(O)/a.json")" "pr https://github.com/yo/r/pull/9 +1 −0 en 1 fichero 1 $(git -C "$C/remoto/yo/r.git" rev-parse factory/issue-1-opt-a)"
ok "sin tabla hasta la última" "$(comentadas)" 0
tiene "de la issue solo se mueve factory:running" "$C/gh.log" "--add-label factory:running"
ok "ni pierde factory:options ni entra en la cola o se bloquea" "$(grep -cE -- '(remove-label factory:options|add-label factory:(ready|blocked))' "$C/gh.log")" 0
ok "el espejo no guarda la rama de la opción" "$(git -C "$C/estado/yo/r.git" for-each-ref refs/heads | wc -l | tr -d ' ')" 0
corre; ok "la segunda, la b" "$rc-$(subida 1-opt-b)-$(subida 1-opt-c)-$(comentadas)" 0-si-no-0
corre; ok "la tercera, la c, y con ella la tabla" "$rc-$(subida 1-opt-c)-$(comentadas)" 0-si-1
TB="$(O)/tabla.md"
ok "la tabla lleva la marca de la fábrica" "$(head -n1 "$TB")" "<!-- exo-factory -->"
tiene "la pregunta" "$TB" "## Opciones para decidir: ¿pregunta-1?"
ok "y una fila por opción" "$(grep -c '^| [ABC] | titulo-[abc] | https://github.com/yo/r/pull/9 |' "$TB")" 3
tiene "las cifras las mide el script" "$TB" "| +1 −0 en 1 fichero | 0 | 1 USD |"; no_tiene "no las pone el agente" "$TB" "+999"
tiene "canario: el agente sí escribió su cifra en el PR" "$RA/pr-final.md" "+999"
tiene "sin comprobación lo dice" "$TB" "no medido: mira la CI del PR"; tiene "la renuncia es la del triaje" "$TB" "| renuncia-c |"
tiene "y cómo se decide" "$TB" "Decidir es mergear uno. Al cerrarse esta issue la fábrica cierra los demás; para ninguna, cierra la issue."
ok "se publica tal cual" "$(cmp -s "$TB" "$C/comentario.md" && echo igual)" igual
corre; ok "con todas construidas no lanza más ni repite la tabla" "$rc-$(corridas)-$(comentadas)" 4-3-1

# Orden: un juego empezado, luego la cola firmada, luego un juego nuevo.
caso opciones-orden '[]' "$(issue 1 yo bien factory:options)" "$(issue 2 yo bien factory:ready)"; plan 1 a b
corre --dry-run; tiene "un juego sin empezar espera a la cola" "$C/err" "elegida la #2"
echo '{"estado":"fallida","motivo":"x"}' > "$(O)/a.json"
corre --dry-run; tiene "uno empezado va antes" "$C/err" "elegida la #1, opción b"

# Una opción que falla no bloquea la issue ni comenta: se anota y sigue la siguiente.
for m in bloqueada gastado protegido; do
  caso "opcion-$m" '[]' "$(issue 1 yo "bien"$'\n'"modo-a: $m" factory:options)"; plan 1 a b
  corre; ok "$m en una opción: sale 1 y queda anotada" "$rc-$(jq -r .estado "$(O)/a.json")-$(subida 1-opt-a)" 1-fallida-no
  no_tiene "$m: la issue no se bloquea" "$C/gh.log" "--add-label factory:blocked"; ok "$m: ni se comenta" "$(comentadas)" 0
  tiene "$m: canario, deja de estar en marcha" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:running"
  corre; ok "$m: la siguiente se construye" "$rc-$(subida 1-opt-b)-$(comentadas)" 0-si-1
  tiene "$m: y la tabla dice cuál no" "$(O)/tabla.md" "| A | titulo-a | no construida: "
done
tiene "el gasto de la que falló sale en la tabla" "$T/opcion-gastado/estado/opciones/yo-r-1/tabla.md" "| 6.1 USD |"
caso opcion-error '[]' "$(issue 1 yo $'bien\nmodo-a: error' factory:options)"; plan 1 a b
corre; ok "error del agente en una opción: sale 3 y no anota nada" "$rc-$(cd "$(O)" && echo *)" 3-plan.json
tiene "deja de estar en marcha" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:running"; no_tiene "y no se firma sola" "$C/gh.log" "--add-label factory:ready"
caso opciones-ninguna '[]' "$(issue 1 yo bloqueada factory:options)"; plan 1 a b
corre; corre
ok "sin ningún PR sale 1 y hay tabla" "$rc-$(comentadas)" 1-1
tiene "y la issue se bloquea con la tabla de informe" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:options --add-label factory:blocked"
tiene "que lo dice" "$C/comentario.md" "Ninguna opción llegó a PR"
caso opcion-secreto '[]' "$(issue 1 yo $'bien\nmodo-a: sec-motivo' factory:options)"; plan 1 a b
corre; corre
no_tiene "un secreto en un motivo no llega a la issue" "$C/comentario.md" "ghp_"; tiene "y se dice" "$C/comentario.md" "búsqueda de secretos"

# Parar: o no queda nada o queda la opción anotada entera, y nunca una segunda tabla.
caso opcion-parada '[]' "$(issue 1 yo $'bien\nmodo-a: lento' factory:options)"; plan 1 a b
bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!
for _ in $(seq 50); do AG="$(cat "$C"/estado/runs/*/agente.pid 2>/dev/null)" && [ -n "$AG" ] && break; sleep 0.1; done
kill -TERM "$dp"; wait "$dp" 2>/dev/null; rc=$?
ok "una señal a media opción: sale 130 y no anota nada" "$rc-$(cd "$(O)" && echo *)-$(comentadas)" 130-plan.json-0
tiene "y la issue deja de estar en marcha" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:running"
for m in bien bloqueada; do
  caso "para-tabla-$m" '[]' "$(issue 1 yo "$m" factory:options)"; plan 1 a b; echo '{"estado":"fallida","motivo":"x","coste":null,"minutos":0}' > "$(O)/a.json"; touch "$C/comentar-lento"
  bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!
  for _ in $(seq 100); do [ -e "$C/comentando" ] && break; sleep 0.1; done
  kill -TERM "$dp"; wait "$dp"; rc=$?
  ok "una señal al publicar la tabla ($m) no la deja a medias" "$rc-$([ -e "$(O)/tabla.publicada" ] && echo si)-$(jq -r .estado "$(O)/b.json")" "$([ "$m" = bien ] && echo 0-si-pr || echo 1-si-fallida)"
  rm "$C/comentar-lento"; corre; ok "ni hay segunda tabla ($m)" "$rc-$(comentadas)" 4-1
done
caso tabla-rota '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/comentar-roto"
corre; corre
ok "si el comentario falla, la tabla queda escrita y sin marcar" "$rc-$([ -s "$(O)/tabla.md" ] && echo si)-$([ -e "$(O)/tabla.publicada" ] || echo no)" 0-si-no
rm "$C/comentar-roto"; corre
ok "el arranque siguiente la publica sin construir" "$rc-$(corridas)-$([ -e "$(O)/tabla.publicada" ] && echo si)-$([ -s "$C/comentario.md" ] && echo si)" 0-2-si-si
corre; ok "y una sola vez" "$rc-$(comentadas)" 4-2

caso sin-plan '[]' "$(issue 1 yo bien factory:options)" "$(issue 2 yo bien factory:ready)"
corre; tiene "una etiqueta sin plan se salta y lo dice" "$C/err" "salto la #1: lleva factory:options sin plan"
ok "y la cola sigue" "$rc-$(subida 2)-$(subida 1-opt-a)" 0-si-no

# El tope de PRs cuenta issues: un juego de opciones ocupa un hueco, y solo hay uno a la vez.
TRES="$(printf '%s\n' "$(borrador 21 5 5-opt-a)" "$(borrador 22 5 5-opt-b)" "$(borrador 23 5 5-opt-c)" | jq -sc .)"
caso opciones-hueco "$TRES" "$(issue 1 yo bien factory:ready)"
FACTORY_WIP=2 corre; ok "tres borradores de una issue ocupan un hueco" "$rc-$(subida 1)" 0-si
caso opciones-otra "$TRES" "$(issue 6 yo bien factory:options)"; plan 6 a b
corre; ok "con borradores abiertos no empieza otro juego" "$rc-$(subida 6-opt-a)" 4-no
tiene "y lo dice" "$C/err" "ya hay otra issue de opciones con borradores abiertos"
caso opciones-sigue "$(printf '%s\n' "$(borrador 21 1 1-opt-a)" "$(borrador 8 7 7)" | jq -sc .)" "$(issue 1 yo bien factory:options)"; plan 1 a b; echo '{"estado":"pr"}' > "$(O)/a.json"
FACTORY_WIP=1 corre; ok "seguir un juego empezado no lo para el tope ni su propio borrador" "$rc-$(subida 1-opt-b)" 0-si

# La comprobación del dueño: sin credenciales, después de leer la rama, y sin bloquear.
caso comprobacion '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b
# shellcheck disable=SC2016 # lo expande la jaula, no este test
FACTORY_CHECK_CMD='env | cut -d= -f1 | sort > "$TMPDIR/../check-env.txt"; echo x > sucio; exit 1' corre
RA="$(echo "$C"/estado/runs/yo-r-1-opt-a-*)"
ok "la comprobación corre sin credenciales" "$(grep -cE 'ANTHROPIC|COOLIFY|GH_TOKEN' "$RA/check-env.txt")" 0
tiene "canario: su entorno se capturó" "$RA/check-env.txt" GH_CONFIG_DIR
ok "que falle no bloquea, y lo que ensucia no se sube" "$rc-$(git -C "$C/remoto/yo/r.git" ls-tree -r --name-only factory/issue-1-opt-a | paste -sd,)" 0-a
FACTORY_CHECK_CMD=true corre
tiene "su fallo sale en la tabla" "$(O)/tabla.md" "| falla (1) |"; tiene "y cuando pasa, también" "$(O)/tabla.md" "| pasa |"

# FACTORY_SIN_PUBLICAR=1: todo el camino sin escribir en GitHub ni en el remoto.
caso ensayo '[]' "$(issue 1 yo bien bug)"; FACTORY_SIN_PUBLICAR=1 corre --issue 1 --dry-run; plan 1 a b
FACTORY_SIN_PUBLICAR=1 corre --issue 1; jq '.coste = 3.6511492999999997' "$(O)/a.json" > "$C/a.tmp" && mv "$C/a.tmp" "$(O)/a.json"
FACTORY_SIN_PUBLICAR=1 corre --issue 1
ok "ensayo: construye las dos opciones sin escribir en GitHub" "$rc-$(corridas)-$(grep -cE '^(issue (edit|comment)|pr create|label create)' "$C/gh.log")" 0-2-0
tiene "canario: gh sí se usó para leer" "$C/gh.log" "pr list"
tiene "lo que no hizo queda apuntado" "$(echo "$C"/estado/runs/yo-r-1-opt-a-*/gh-no-hecho.log)" "pr create"
ok "nada en el remoto" "$(git -C "$C/remoto/yo/r.git" for-each-ref | wc -l | tr -d ' ')" 1
ok "las ramas quedan en el espejo, fuera de refs/heads" "$(git -C "$C/estado/yo/r.git" for-each-ref --format='%(refname)' refs/opciones refs/heads | paste -sd,)" "refs/opciones/issue-1-opt-a,refs/opciones/issue-1-opt-b"
ok "y la tabla, en su fichero y sin darla por publicada" "$([ -s "$(O)/tabla.md" ] && echo si)-$([ -e "$(O)/tabla.publicada" ] || echo no)" si-no
# Vistos en el ensayo real con la #378: el coste salía con quince decimales y, con el juego entero, --issue salía con 2.
tiene "el coste sale redondeado a céntimos" "$(O)/tabla.md" "| 3.65 USD |"
FACTORY_SIN_PUBLICAR=1 corre --issue 1; ok "con el juego entero, --issue no tiene nada que lanzar" "$rc-$(corridas)" 4-2

# ── Lo que encontró la revisión ──
# Ensayo y real no comparten estado, y un ensayo no coge de la cola: reconstruiría la misma issue en cada arranque.
ok "el ensayo marca su estado" "$([ -e "$C/estado/ENSAYO" ] && echo si)" si
: > "$C/gh.log"; corre
ok "una corrida real no entra en el estado de un ensayo" "$rc-$(wc -l < "$C/gh.log" | tr -d ' ')" 2-0; tiene "y lo dice" "$C/err" "es de un ensayo"
FACTORY_SIN_PUBLICAR=1 corre; ok "el ensayo no coge de la cola" "$rc-$(corridas)" 2-2; tiene "y dice cómo" "$C/err" "--issue"
caso ensayo-en-real '[]' "$(issue 1 yo bien bug)"; corre --issue 1
FACTORY_SIN_PUBLICAR=1 corre --issue 1; ok "un ensayo no entra en un estado real" "$rc-$(corridas)-$([ -e "$C/estado/ENSAYO" ] || echo no)" 2-1-no
(unset FACTORY_STATE; FACTORY_SIN_PUBLICAR=1 corre --issue 1; echo "$rc" > "$C/rc"); ok "ni corre sin un FACTORY_STATE aparte" "$(cat "$C/rc")-$(corridas)" 2-1

# Un borrador propio sin anotar (la corrida murió entre abrirlo y anotarlo) se retoma: ni para el juego ni se construye otra vez.
caso retoma '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/pr-vivos"
corre; ok "canario: la opción a tiene su borrador y está anotada" "$rc-$(jq length "$C/prs.json")-$(jq -r .estado "$(O)/a.json")" 0-1-pr
rm "$(O)/a.json"; FACTORY_WIP=1 corre
ok "un borrador propio sin anotar se anota sin construir otra vez" "$rc-$(corridas)-$(jq -r '"\(.estado) \(.pr) \(.sha) \(.diff)"' "$(O)/a.json")" "0-1-pr https://github.com/yo/r/pull/9 $(git -C "$C/remoto/yo/r.git" rev-parse factory/issue-1-opt-a) +1 −0 en 1 fichero"
no_tiene "y no se toma por el juego de otra issue" "$C/err" "otra issue de opciones"
corre; ok "el juego sigue con la b" "$rc-$(corridas)-$(subida 1-opt-b)-$(comentadas)" 0-2-si-1
rm "$(O)/b.json"; corre --issue 1; ok "también lanzada con --issue" "$rc-$(corridas)-$(jq -r .estado "$(O)/b.json")" 0-2-pr
caso retoma-rara "[$(borrador 21 1 1-opt-a | jq -c '. + {headRefOid: "0123456789012345678901234567890123456789", url: "https://github.com/yo/r/pull/21"}')]" "$(issue 1 yo bien factory:options)"; plan 1 a b
corre; ok "un borrador cuyo commit no se conoce no se anota con medidas inventadas" "$rc-$(cd "$(O)" && echo *)-$(corridas)" 2-plan.json-0

# Publicar a medias (el borrador no se abre, la rama no sube): el juego se para a la vista, sin anotar la opción
# como hecha ni como fallida, sin construir las demás, y el arranque siguiente solo termina de publicar.
caso pr-roto '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/pr-vivos" "$C/pr-roto"
corre; ok "si el borrador no se abre sale 2 y la opción queda pendiente, ni hecha ni fallida" "$rc-$(cd "$(O)" && echo *)-$(subida 1-opt-a)" "2-a.pendiente.json plan.json-si"
tail -n1 "$C/err" > "$C/ultima"; tiene "la última línea, la que enseña estado, dice qué pasa" "$C/ultima" "no se pudo abrir su PR en borrador"
no_tiene "la issue no se bloquea" "$C/gh.log" "--add-label factory:blocked"; ok "ni se comenta" "$(comentadas)" 0
tiene "canario: deja de estar en marcha" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:running"
corre; ok "el arranque siguiente solo reintenta el PR: ni reconstruye la a ni pasa a la b" "$rc-$(corridas)-$(grep -c '^pr create' "$C/gh.log")-$(subida 1-opt-b)" 2-1-4-no
rm "$C/pr-roto"; corre
ok "cuando el PR se abre, anota lo que midió aquella corrida" "$rc-$(corridas)-$(jq -r '"\(.estado) \(.pr) \(.diff) \(.coste)"' "$(O)/a.json")-$([ -e "$(O)/a.pendiente.json" ] || echo no)" "0-1-pr https://github.com/yo/r/pull/9 +1 −0 en 1 fichero 1-no"
corre; ok "y entonces sigue la b, con su tabla" "$rc-$(subida 1-opt-b)-$(comentadas)-$(grep -c '^| [AB] | titulo-[ab] | https' "$(O)/tabla.md")" 0-si-1-2
caso pr-roto-movida '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/pr-roto"; corre; rm "$C/pr-roto"
git -C "$C/semilla" commit -q --allow-empty -m otro; git -C "$C/semilla" push -qf "$C/remoto/yo/r.git" main:factory/issue-1-opt-a
corre; ok "si la rama subida ya no es la que se anotó, no se reutiliza" "$rc-$(grep -c '^pr create' "$C/gh.log")-$(jq -r .estado "$(O)/a.json")" 1-3-fallida
caso push-roto '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/pr-vivos" "$C/push-roto"
printf '#!/bin/sh\n[ ! -e "%s/push-roto" ]\n' "$C" > "$C/remoto/yo/r.git/hooks/pre-receive"; chmod +x "$C/remoto/yo/r.git/hooks/pre-receive"
corre; ok "si la rama no sube, la opción tampoco se da por fallida" "$rc-$(cd "$(O)" && echo *)-$(subida 1-opt-a)" "2-a.pendiente.json plan.json-no"
ok "lo pendiente guarda el cuerpo del PR que no se abrió" "$([ -s "$(jq -r .cuerpo "$(O)/a.pendiente.json")" ] && echo si)" si
rm "$C/push-roto"; corre; ok "y después se sube y se publica sin construirla otra vez" "$rc-$(corridas)-$(subida 1-opt-a)-$(jq -r .estado "$(O)/a.json")" 0-1-si-pr
caso reserva-rota '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; touch "$C/editar-roto"
corre; ok "si no se puede reservar, la opción no se quema: no ha gastado nada" "$rc-$(cd "$(O)" && echo *)-$(corridas)" 2-plan.json-0
rm "$C/editar-roto"; corre; ok "y al arranque siguiente se construye" "$rc-$(subida 1-opt-a)" 0-si

# El texto del triaje (pregunta, título, renuncia) se publica: sin rutas de la máquina ni menciones sueltas.
caso opcion-ruta '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b
jq --arg h "$HOME" '.pregunta = "¿\($h)/y o @alguien?" | .opciones[0].titulo = "mira \($h)/secreto/x.py" | .opciones[1].renuncia = "pierde @otro-mas"' "$(O)/plan.json" > "$C/plan.json"; mv "$C/plan.json" "$(O)/plan.json"
corre; corre; PA="$(echo "$C"/estado/runs/yo-r-1-opt-a-*/pr-final.md)"
ok "ni la tabla ni el PR llevan la ruta local que escribió el triaje" "$(cat "$(O)/tabla.md" "$PA" | grep -c "$HOME")" 0
tiene "canario: ese texto sí llega a la tabla" "$(O)/tabla.md" "mira ~/secreto/x.py"; tiene "y al PR" "$PA" "mira ~/secreto/x.py"
# shellcheck disable=SC2016 # las comillas invertidas son el texto que se espera
tiene "las menciones van como código" "$(O)/tabla.md" '¿~/y o `@alguien`?'; ok "y ninguna queda suelta" "$(grep -cE '(^|[^`])@(alguien|otro-mas)' "$(O)/tabla.md")" 0
# La búsqueda de secretos va antes de recortar: un recorte puede partir un token y dejar pasar su principio.
caso opcion-secreto-largo '[]' "$(issue 1 yo $'bien\nmodo-a: sec-largo' factory:options)"; plan 1 a b
corre; corre; tiene "un secreto que el recorte partiría tampoco pasa" "$C/comentario.md" "búsqueda de secretos"; no_tiene "ni su principio" "$C/comentario.md" "aaaaaaaa"
caso opcion-enorme '[]' "$(issue 1 yo $'bien\nmodo-a: motivo-enorme' factory:options)"; plan 1 a b
corre; corre; tiene "una tabla que no cabe se recorta después y lo dice" "$C/comentario.md" "… recortada"; ok "y cabe en GitHub" "$([ "$(jq -Rs length "$C/comentario.md")" -lt 65536 ] && echo si)" si

# Reabierta y con opciones por construir, la issue deja de darse por recogida.
caso reabierta '[]' "$(issue 1 yo bien factory:options)"; plan 1 a b; echo '{"estado":"fallida","motivo":"x"}' > "$(O)/a.json"; touch "$(O)/cerrada"
corre; ok "una issue reabierta que sigue construyendo se volverá a recoger" "$rc-$([ -e "$(O)/cerrada" ] || echo no)" 0-no
touch "$(O)/cerrada"; corre; ok "y también con todo construido: abierta y con factory:options no está recogida" "$rc-$([ -e "$(O)/cerrada" ] || echo no)" 4-no
# Un juego a la vez, también con --issue y aunque el empezado no tenga borradores.
caso dos-juegos '[]' "$(issue 1 yo bien factory:options)" "$(issue 2 yo bien factory:options)"; plan 1 a b; plan 2 a b; echo '{"estado":"fallida","motivo":"x"}' > "$(O)/a.json"
corre --dry-run --issue 2; ok "con --issue tampoco empieza un juego si hay otro a medias" "$rc" 2; tiene "y lo dice" "$C/err" "otro juego de opciones a medias"
corre --dry-run; tiene "canario: el que está a medias sí se elige" "$C/err" "elegida la #1, opción b"

# ── Fallos puntuales de GitHub y de la máquina ──
creados() { grep -c '^pr create' "$C/gh.log"; }
con_corrida() { find "$C/estado/runs" -name "$1" | wc -l | tr -d ' '; }
# shellcheck disable=SC2016 # las comillas invertidas son de Markdown
orden_del_bloqueo() { sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p' "$C/comentario.md" | head -n1; } # la que Paul pega

caso pr-una-vez '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/pr-roto" "$C/una-vez" "$C/pr-vivos"; corre
ok "si abrir el PR falla una vez, acaba con un solo PR" "$rc-$(creados)-$(jq length "$C/prs.json")" 0-2-1
no_tiene "y sin bloquear" "$C/gh.log" "--add-label factory:blocked"; no_tiene "ni comentar" "$C/gh.log" "issue comment"
caso pr-miente '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/pr-vivos" "$C/pr-miente"; corre
ok "si el error llega con el PR creado, lo encuentra y no abre otro" "$rc-$(creados)-$(cat "$C/out")" "0-1-https://github.com/yo/r/pull/9"

caso pr-nunca '[]' "$(issue 1 yo titulo-raro factory:ready)"; touch "$C/pr-roto"; LC_ALL=C corre
ok "si no se abre nunca, tres intentos y bloquea" "$rc-$(creados)-$(subida 1)" 1-3-si; tiene "la bloquea" "$C/gh.log" "--add-label factory:blocked"
no_tiene "el comentario no lleva la ruta de la máquina" "$C/comentario.md" "$HOME"; no_tiene "ni la del estado" "$C/comentario.md" "$C"
rm "$C/pr-roto"; : > "$C/gh.log"; (cd / && bash -c "$(orden_del_bloqueo)") > "$C/orden.out" 2>&1
ok "la orden del comentario abre el PR tal cual" "$?-$(tail -n1 "$C/orden.out")-$(creados)" "0-https://github.com/yo/r/pull/9-1"
# shellcheck disable=SC2016 # el título va literal
tiene "con su título y su cuerpo" "$C/gh.log" '--head factory/issue-1 --title fix: "año" $HOME `id` '"'x' --body-file pr-final.md"; tiene "y le quita la etiqueta" "$C/gh.log" "issue edit 1 -R yo/r --remove-label factory:blocked"

# GitHub caído del todo: tampoco deja etiquetar ni comentar, y la corrida ya está pagada.
caso caido '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/pr-roto" "$C/comentar-roto"; echo "factory:blocked" > "$C/editar-roto"; corre
ok "caído del todo, sale 1" "$rc-$(creados)-$(grep -c '^issue comment' "$C/gh.log")" 1-3-3; tiene "y la orden no se pierde" "$C/err" "gh pr create -R yo/r"
tiene "queda en la corrida" "$(echo "$C"/estado/runs/*/comentario/comentario.md)" "gh pr create -R yo/r"

hook_push() { printf '#!/bin/sh\necho x >> "%s/pushes"\n[ ! -e "%s/push-roto" ] || { [ ! -e "%s/una-vez" ] || rm "%s/push-roto"; exit 1; }\n%s\n' "$C" "$C" "$C" "$C" "${1:-}" > "$C/remoto/yo/r.git/hooks/pre-receive"; chmod +x "$C/remoto/yo/r.git/hooks/pre-receive"; }
caso push-una-vez '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/push-roto" "$C/una-vez"; hook_push; corre
ok "si la rama no sube a la primera, reintenta" "$rc-$(subida 1)-$(wc -l < "$C/pushes" | tr -d ' ')" 0-si-2
caso push-nunca '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/push-roto"; hook_push; corre
ok "si no sube nunca, bloquea sin intentar el PR" "$rc-$(subida 1)-$(creados)" 1-no-0; no_tiene "sin la ruta de la máquina" "$C/comentario.md" "$C"
rm "$C/push-roto"; (cd / && bash -c "$(orden_del_bloqueo)") > "$C/orden.out" 2>&1
ok "y la orden del comentario sube la rama y abre el PR" "$?-$(subida 1)-$(creados)" 0-si-1

# Reservar: nada gastado, nada bloqueado, y la cola no se atasca detrás.
caso reservar-nunca '[]' "$(issue 1 yo bien factory:ready)" "$(issue 2 yo bien factory:ready)"; echo 'issue edit 1 ' > "$C/editar-roto"; corre
ok "si no se puede reservar sale 2 sin lanzar al agente" "$rc-$(con_corrida resultado.json)-$(con_corrida src)" 2-0-0
no_tiene "sin bloquear la issue" "$C/gh.log" "--add-label factory:blocked"; no_tiene "ni comentar" "$C/gh.log" "issue comment"
corre; ok "la corrida siguiente coge la de detrás" "$rc-$(subida 2)-$(subida 1)" 0-si-no
rm "$C/editar-roto"; issue 1 yo bien factory:ready | jq -s . > "$C/issues.json"; corre
ok "y la que falló sigue en la cola" "$rc-$(subida 1)" 0-si
caso reservar-turnos '[]' "$(issue 1 yo bien factory:ready)" "$(issue 2 yo bien factory:ready)"; mkdir -p "$C/estado/reservas"
ahora="$(date +%s)"; printf '%s\n' "1 $((ahora - 60))" "2 $((ahora - 600))" > "$C/estado/reservas/yo-r"; corre --dry-run; tiene "entre dos que fallaron, la que lleva más esperando" "$C/err" "elegida la #2"
printf '%s\n' "1 $((ahora - 90000))" > "$C/estado/reservas/yo-r"; corre --dry-run; tiene "un fallo de ayer ya no la retrasa" "$C/err" "elegida la #1"
printf '%s\n' "ba{sura" "1 x" "1 $ahora" > "$C/estado/reservas/yo-r"; corre --dry-run; tiene "una línea ilegible ni para la cola ni borra las demás" "$C/err" "elegida la #2"
# gh añade y quita etiquetas en llamadas distintas: a medias, la issue no puede quedarse sin ninguna de las dos.
caso reservar-medias '[]' "$(issue 1 yo bien factory:ready)"; echo 'remove-label factory:ready' > "$C/editar-roto"; corre
ok "a medias también sale 2" "$rc-$(con_corrida resultado.json)" 2-0; tail -n2 "$C/gh.log" | paste -sd'|' > "$C/ultimas"
tiene "y la deshace, primero la firma" "$C/ultimas" "issue edit 1 -R yo/r --add-label factory:ready|issue edit 1 -R yo/r --remove-label factory:running"
ok "primero se añade running y después se quita ready" "$(grep '^issue edit' "$C/gh.log" | head -n2 | paste -sd'|')" "issue edit 1 -R yo/r --add-label factory:running|issue edit 1 -R yo/r --remove-label factory:ready"
caso reservar-a-medias-antes '[]' "$(issue 1 yo bien factory:ready | jq -c '.labels += [{name:"factory:running"}]')"; corre
ok "una reserva que se quedó a medias se construye sola" "$rc-$(subida 1)" 0-si
caso muerta '[]' "$(issue 1 yo bien factory:running)"; corre; ok "canario: una corrida muerta no" "$rc-$(subida 1)" 4-no
caso reservar-atascada '[]' "$(issue 1 yo bien factory:ready)"; echo 'remove-label' > "$C/editar-roto"; corre
tail -n1 "$C/err" > "$C/ultima"; tiene "si no se puede deshacer, la última línea lo dice" "$C/ultima" "a mano"; no_tiene "y no dice que volvió a como estaba" "$C/err" "vuelve a como estaba"

# 137 es un SIGKILL: de `timeout`, si se acabó el tiempo; antes, de la máquina.
caso matado '[]' "$(issue 1 yo matado factory:ready)"; corre
ok "un SIGKILL ajeno devuelve la issue" "$rc-$(subida 1)" 3-no; no_tiene "sin bloquearla" "$C/gh.log" "--add-label factory:blocked"; tiene "vuelve a la cola" "$C/gh.log" "--add-label factory:ready"
tiene "y dice qué fue" "$C/err" "memoria"; no_tiene "no que se agotara el tiempo" "$C/err" "se agotó el tiempo"
for m in lento sordo; do
  caso "tiempo-$m" '[]' "$(issue 1 yo "$m" factory:ready)"; sed 's/--kill-after=60s/--kill-after=1s/' "$D" > "$C/fd.sh"; cp scripts/factory-espejo.sh scripts/factory-supresiones.sh "$C/"
  FACTORY_TIMEOUT=0.02m bash "$C/fd.sh" yo/r > "$C/out" 2> "$C/err"; rc=$?
  ok "$m: agotar el tiempo sí la bloquea" "$rc" 1; tiene "$m: y lo dice" "$C/comentario.md" "se agotó el tiempo"
done

# Una llamada de red colgada no se queda con el lock.
# Si falla, dice la salida, los segundos y lo que contó el despachador.
a_tiempo() { local t=$((SECONDS - t0)); if [ "$rc" -ne 0 ] && [ "$t" -lt 10 ]; then echo si; else echo "salida $rc en $t s: $(tail -n 5 "$C/err") / $(tail -n 5 "$C/gh.log")"; fi; }
libre() { flock -n "$C/estado/lock" true && echo libre || echo cogido; }
for q in "pr list" "issue edit" "pr create"; do
  caso "colgado-${q// /-}" '[]' "$(issue 1 yo bien factory:ready)"; echo "$q" > "$C/colgado"; t0=$SECONDS
  FACTORY_NET_TIMEOUT=0.2s corre; ok "«gh $q» colgado no se queda para siempre" "$(a_tiempo)-$(libre)" si-libre
done
caso colgado-push '[]' "$(issue 1 yo bien factory:ready)"; hook_push "sleep 12"; t0=$SECONDS
FACTORY_NET_TIMEOUT=1s corre; ok "ni un push colgado" "$rc-$(a_tiempo)-$(libre)" 1-si-libre
# timeout saca a gh del grupo de la terminal: sin trap, Ctrl-C mientras se elige no haría nada.
caso ctrl-c '[]' "$(issue 1 yo bien factory:ready)"; echo "issue list" > "$C/colgado"
set -m; FACTORY_NET_TIMEOUT=2s bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!; set +m
for _ in $(seq 50); do grep -q "^issue list" "$C/gh.log" && break; sleep 0.1; done
kill -INT -- "-$dp"; wait "$dp" 2>/dev/null; ok "Ctrl-C mientras elige: sale 130" "$?" 130

# Donde el script ignora las señales, un Ctrl-C (que llega al grupo entero) tampoco mata a su gh.
caso ctrl-c-dos-veces '[]' "$(issue 1 yo lento factory:ready)"; touch "$C/devolver-lento"
set -m; bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!; set +m
for _ in $(seq 100); do [ -s "$(echo "$C"/estado/runs/*/agente.pid)" ] && break; sleep 0.1; done; kill -INT -- "-$dp"
for _ in $(seq 100); do [ -e "$C/devolviendo" ] && break; sleep 0.1; done; kill -INT -- "-$dp"; wait "$dp" 2>/dev/null
ok "un segundo Ctrl-C mientras devuelve la issue no le quita la firma" "$?-$(cat "$C/devuelta" 2>/dev/null)-$(grep -c -- '--add-label factory:ready' "$C/gh.log")" 130-si-1
caso ctrl-c-publicando '[]' "$(issue 1 yo bien factory:ready)"; touch "$C/pr-lento"
set -m; bash "$D" yo/r > "$C/out" 2> "$C/err" & dp=$!; set +m
for _ in $(seq 100); do [ -e "$C/creando" ] && break; sleep 0.1; done
kill -INT -- "-$dp"; wait "$dp" 2>/dev/null; ok "Ctrl-C al publicar no corta el gh en marcha" "$?-$(creados)" 0-1
FACTORY_RETRY_WAIT=10s corre; ok "una espera que no es un número se rechaza al empezar" "$rc" 2
# Con el tope lleno, un juego empezado sigue aunque su reserva fallara y haya otra firmada delante.
caso tope-y-reserva "$(borrador 21 1 1-opt-a | jq -sc .)" "$(issue 1 yo bien factory:options)" "$(issue 2 yo bien factory:ready)"; plan 1 a b; echo '{"estado":"pr"}' > "$(O)/a.json"
mkdir -p "$C/estado/reservas"; echo "1 $(date +%s)" > "$C/estado/reservas/yo-r"; FACTORY_WIP=1 corre --dry-run; tiene "el tope no para un juego empezado que no se pudo reservar" "$C/err" "elegida la #1, opción b"

# El registro con el que `factory estado` cuenta los PR mergeados sin tocar.
caso registro '[]' "$(issue 1 yo bien factory:ready)"; corre
ok "guarda la URL y el sha entregado" "$(jq -r '"\(.url) \(.sha) \(.issue)"' "$C"/estado/runs/*/pr.json)" "https://github.com/yo/r/pull/9 $(git -C "$C/remoto/yo/r.git" rev-parse factory/issue-1) 1"
ok "un ensayo no registra un PR que no existe" "$(find "$T/ensayo/estado/runs" -name pr.json | wc -l | tr -d ' ')" 0

echo "test-factory-dispatch: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
