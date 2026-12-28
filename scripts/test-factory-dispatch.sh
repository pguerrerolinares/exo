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
case "$1 $2" in
  "pr list") cat "$F/prs.json" ;;
  "issue list") cat "$F/issues.json" ;;
  "repo view") echo main ;;
  "issue view") [ -s "$F/comentarios.json" ] || exit 1; cat "$F/comentarios.json" ;;
  "issue comment") [ ! -e "$F/comentar-lento" ] || { touch "$F/comentando"; sleep 1; }; while [ $# -gt 1 ]; do [ "$1" != --body-file ] || cat "$2" > "$F/comentario.md"; shift; done ;;
  "pr create") [ ! -e "$F/pr-lento" ] || { touch "$F/creando"; sleep 1; }; echo "https://github.com/yo/r/pull/9" ;;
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
  supresion) echo 'x = 1  # noqa: E501' > a.py ;;
  lento) echo $$ > "$RUN/agente.pid"; sleep 8 ;;
  *) echo x > a ;;
esac
git add -A; git commit -qm "fix: x" > /dev/null # sin cambios protesta por stdout, que es el JSON
echo '{"is_error":false,"total_cost_usd":1,"duration_ms":60000}'
CL
chmod +x "$T/bin/gh" "$T/bin/claude" "$T/bin/exo"

export HOME="$T/home" GIT_CONFIG_NOSYSTEM=1
git config --global user.name t; git config --global user.email t@t.invalid; git config --global init.defaultBranch main
PUERTO="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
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
tiene "vuelve a la cola" "$C/gh.log" "--remove-label factory:running --add-label factory:ready"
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
  tiene "$sig: la issue vuelve a la cola" "$C/gh.log" "--remove-label factory:running --add-label factory:ready"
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

echo "test-factory-dispatch: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
