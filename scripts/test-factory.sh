#!/usr/bin/env bash
# Test de scripts/factory con `gh`, `claude`, `exo` y `systemctl` falsos y remotos locales:
# ni red, ni cuenta, ni systemd. Caza que el timer gaste de más, que lance con una parada
# puesta, que el triaje o el resumen escriban en GitHub y que una orden montada no funcione.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
pass=0 fail=0
ok() { if [ "$2" = "$3" ]; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: esperaba «$3», salió «$2»"; fi; }
tiene() { if grep -qF -- "$3" "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: falta «$3» en:"; cat "$2"; fi; }
no_tiene() { if grep -qF -- "$3" "$2"; then fail=$((fail+1)); echo "[FAIL] $1: sobra «$3» en:"; cat "$2"; else pass=$((pass+1)); fi; }

mkdir -p "$T/bin" "$T/home/.config/exo-factory"
# Los datos de cada repo están en $F/<repo>/; -R lo dice, y dentro del espejo, su carpeta.
cat > "$T/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "$*" >> "$F/gh.log"
r=""; a=("$@"); for i in "${!a[@]}"; do [ "${a[$i]}" != -R ] || r="${a[$((i+1))]#*/}"; done
[ -n "$r" ] || { r="${PWD##*/}"; r="${r%.git}"; }
[ ! -e "$F/$r/caido" ] || exit 1
case "$1 $2" in
  "pr list") case "$*" in *"--state all"*) [ ! -e "$F/$r/colgado" ] || exec sleep 12; cat "$F/$r/todos.json" 2>/dev/null || echo '[]'; exit ;; esac
    [ ! -e "$F/prs-basura" ] || { echo "<html>no es JSON"; exit 0; }; cat "$F/$r/prs.json" ;;
  "issue list") jq '[.[] | select((.state // "OPEN") == "OPEN")]' "$F/$r/issues.json" ;; # como --state open
  "repo view") case "$*" in *mergeCommitAllowed*) echo "main true" ;; *) echo main ;; esac ;;
  "issue view") case "$*" in *state*) jq --argjson n "$3" '.[] | select(.number == $n) | {state: (.state // "OPEN"), author, labels, url: (.url // "x/issues/1")}' "$F/$r/issues.json" ;; *) echo '{"comments":[]}' ;; esac ;;
  "pr view") jq -r --argjson n "$3" '.[] | select(.number == $n) | ["OPEN", "false", "main", .headRefOid, .headRefName, "CLEAN"] | join(" ")' "$F/$r/prs.json" ;;
  "pr checks") jq -r --argjson n "$3" '.[] | select(.number == $n) | .ci' "$F/$r/prs.json" ;;
  "pr create") [ ! -e "$F/pr-roto" ] || exit 1; echo "https://github.com/yo/r/pull/9" ;;
  "pr close") [ ! -e "$F/cerrar-roto" ] || exit 1 ;;
  "api "*) exit 1 ;;
esac
GH
cat > "$T/bin/exo" <<'EXO'
#!/usr/bin/env bash
exit 0
EXO
cat > "$T/bin/systemctl" <<'SC'
#!/usr/bin/env bash
echo "$*" >> "$F/systemctl.log"
SC
# Hace de constructor y de triador. El entorno le llega vacío: los modos van en la issue o en el prompt.
cat > "$T/bin/claude" <<'CL'
#!/usr/bin/env bash
RUN="${PWD%/src*}"; F="$(cat "$HOME/caso")"; prompt="$(cat)"
echo "$RUN" >> "$F/claude.log"; printf '%s\n' "$@" > "$RUN/args.txt"; env > "$RUN/env.txt"
if grep -q "^Clasifica" <<<"$prompt"; then
  [ ! -e "$F/triaje-lento" ] || { echo $$ > "$F/vivo"; exec sleep 20; }
  [ ! -e "$F/triaje-roto" ] || { echo '{"is_error":true,"total_cost_usd":0.4}'; exit 1; }
  # Una segunda línea «opciones: a,b» en el cuerpo hace que el triador proponga esas opciones.
  sed '1,/^Issues:/d' <<<"$prompt" | jq '{is_error:false, total_cost_usd:0.25, structured_output:{issues:([.[] | (.cuerpo | split("\n")) as $b | ($b[0] // "" | sub("^clase: "; "")) as $c
    | {numero, clase:$c, motivo:"motivo-\(.numero)\u001b[31m", pregunta:(if $c == "decision" then "¿pregunta-\(.numero)?" else "" end), donde:(if $c == "resuelta" then "a.py:3" else null end),
       opciones:(if ($b[1] // "" | startswith("opciones: ")) then $b[1] | sub("^opciones: "; "") | split(",") | map({id: ., titulo: "titulo-\(.)\u001b[31m", renuncia: "renuncia-\(.)"}) else null end)}]
    + [{numero:999,clase:"apta",motivo:"nadie la pidió"}])}}'
  exit 0
fi
echo "fix: x" > "$RUN/titulo.txt"; echo cuerpo > "$RUN/pr.md"
case "$(sed -n 's/^modo: //p' "$RUN/issue.md")" in
  error) echo '{"is_error":true,"total_cost_usd":0.1}'; exit 1 ;;
  parada-y-error) printf 'manual\nmía\n' > "$F/estado/STOP"; echo '{"is_error":true,"total_cost_usd":0.1}'; exit 1 ;;
  lento) touch "$F/vivo"; sleep 20 ;;
esac
echo x > a; git add -A; git commit -qm "fix: x"; echo '{"is_error":false,"total_cost_usd":1.5}'
CL
chmod +x "$T"/bin/*
export FACTORY_RETRY_WAIT=0
export HOME="$T/home" GIT_CONFIG_NOSYSTEM=1 PATH="$T/bin:$PATH" ANTHROPIC_API_KEY=secreto
unset FACTORY_SIN_PUBLICAR FACTORY_CHECK_CMD # heredados de quien llama (un ensayo en marcha) cambian lo que se prueba
git config --global user.name t; git config --global user.email t@t.invalid; git config --global init.defaultBranch main
FACTORY_ADB_PORT="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"; export FACTORY_ADB_PORT

# Una copia de exo que sí es un checkout principal: este repo puede ser un worktree.
EXO="$T/mi exo"; mkdir -p "$EXO/scripts" "$EXO/plugins/exo/skills/coordinate/scripts"
cp scripts/factory scripts/factory-dispatch.sh scripts/factory-espejo.sh scripts/factory-supresiones.sh "$EXO/scripts/"
cp plugins/exo/skills/coordinate/scripts/tanda "$EXO/plugins/exo/skills/coordinate/scripts/"
git init -q "$EXO"; git -C "$EXO" add -A; git -C "$EXO" commit -qm exo
git init -q --bare "$T/exo.git"; git -C "$EXO" remote add origin "$T/exo.git"; git -C "$EXO" push -q origin main

issue() { # issue <n> <autor> <cuerpo> <etiqueta|-> [comentario del dueño]
  jq -cn --argjson n "$1" --arg a "$2" --arg b "$3" --arg l "$4" --arg c "${5:-}" \
    '{number:$n,title:"título \($n)",body:$b,author:{login:$a},labels:(if $l == "-" then [] else [{name:$l}] end),createdAt:"2026-01-0\($n)",
      comments:(if $c == "" then [] else [{author:{login:"Yo"},body:$c}] end)}'
}
pon() { local r="$1"; shift; if [ $# -eq 0 ]; then echo '[]'; else printf '%s\n' "$@" | jq -s .; fi > "$C/$r/issues.json"; }
caso() { # caso <nombre> <repos...>: remotos y estado nuevos, sin issues ni PR
  C="$T/$1"; shift; mkdir -p "$C/remoto/yo"; export F="$C" FACTORY_STATE="$C/estado" FACTORY_REMOTE_BASE="$C/remoto"
  : > "$C/gh.log"; : > "$C/claude.log"; echo "$C" > "$HOME/caso"; : > "$HOME/.config/exo-factory/repos"
  local r; for r in "$@"; do
    echo "yo/$r # prioridad" >> "$HOME/.config/exo-factory/repos"; mkdir -p "$C/$r"; echo '[]' > "$C/$r/prs.json"; pon "$r"
    git init -q --bare "$C/remoto/yo/$r.git"; git init -q "$C/semilla-$r"
    git -C "$C/semilla-$r" commit -q --allow-empty -m inicio; git -C "$C/semilla-$r" push -q "$C/remoto/yo/$r.git" main
  done
}
f() { bash "$EXO/scripts/factory" "$@" > "$C/out" 2> "$C/err"; rc=$?; }
lanzadas() { wc -l < "$C/claude.log" | tr -d ' '; }
escribe_gh() { grep -cE '^(issue (edit|comment|close|create)|pr (create|merge|edit|comment|close)|label|api .*-X)' "$C/gh.log"; }
sin_triaje() { mkdir -p "$C/estado/triaje"; local r; for r in "$@"; do touch "$C/estado/triaje/yo-$r.ultimo"; done; }

# ── tick ──
caso tick r; pon r "$(issue 1 yo "modo: bien" factory:ready)" "$(issue 2 yo "modo: bien" factory:ready)"
f tick; ok "el tick construye, y una sola cosa" "$rc-$(lanzadas)" 0-1
tiene "abre el PR" "$C/out" "pull/9"; no_tiene "el despachador no se encuentra el lock cogido" "$C/err" "otra en marcha"
ok "con el presupuesto del tick" "$(grep -A1 -x -- --max-budget-usd "$(echo "$C"/estado/runs/yo-r-1-*/args.txt)" | tail -n1)" 6

caso fusible r; pon r "$(issue 1 yo "modo: error" factory:ready)"
f tick; ok "un error del agente pone la parada" "$rc-$(lanzadas)-$([ -s "$C/estado/STOP" ] && echo si)" 0-1-si
tiene "la issue vuelve a la cola" "$C/gh.log" "--add-label factory:ready"; no_tiene "sin comentario" "$C/gh.log" "issue comment"
quedan=$(($(head -n1 "$C/estado/STOP") - $(date +%s))); ok "caduca a las 5 h" "$([ "$quedan" -gt 17900 ] && [ "$quedan" -le 18000 ] && echo si)" si
f tick; ok "el siguiente tick no lanza nada" "$rc-$(lanzadas)" 0-1; tiene "y dice por qué" "$C/err" "yo/r"
f estado; tiene "estado enseña la parada" "$C/out" "parada fusible hasta"
sed -i "1s/.*/$(($(date +%s) - 1))/" "$C/estado/STOP"; f tick; ok "caducada, vuelve a lanzar" "$(lanzadas)" 2

caso manual r; pon r "$(issue 1 yo "modo: error" factory:ready)"
f parar me voy de viaje; f tick; ok "la parada a mano frena" "$(lanzadas)" 0; tiene "con su motivo" "$C/err" "me voy de viaje"
touch -d '10 days ago' "$C/estado/STOP"; f tick; ok "y no caduca" "$(lanzadas)" 0
f seguir; ok "seguir la quita" "$rc-$([ -e "$C/estado/STOP" ] || echo no)" 0-no
: > "$C/estado/STOP"; f tick; ok "un STOP vacío también frena" "$(lanzadas)" 0

caso manual-gana r; pon r "$(issue 1 yo "modo: parada-y-error" factory:ready)"
f tick; ok "el fusible no pisa una parada puesta durante la corrida" "$(lanzadas)-$(head -n1 "$C/estado/STOP")" 1-manual

caso parado r; pon r "$(issue 1 yo "modo: lento" factory:ready)"
set -m; bash "$EXO/scripts/factory" tick > "$C/out" 2> "$C/err" & tp=$!; set +m
for _ in $(seq 100); do [ -e "$C/vivo" ] && break; sleep 0.1; done
kill -TERM -- "-$tp"; wait "$tp"; rc=$?
ok "systemctl stop: el tick acaba bien" "$rc-$(lanzadas)" 0-1
tiene "y la issue ya está devuelta cuando acaba" "$C/gh.log" "--add-label factory:ready"; no_tiene "sin comentario" "$C/gh.log" "issue comment"
ok "una señal no pone el fusible" "$([ -e "$C/estado/STOP" ] || echo no)" no

caso dos r s; sin_triaje r s; touch "$C/r/caido"; pon s "$(issue 1 yo "modo: bien" factory:ready)"
f tick; ok "una salida 2 pasa al repo siguiente" "$(lanzadas)-$([ -e "$C/estado/STOP" ] || echo no)" 1-no
rm "$C/r/caido"; f estado; tiene "y estado enseña su mensaje" "$C/out" "salida 2: factory-dispatch: gh no pudo leer los PRs de yo/r"
pon s; f tick; ok "la salida 4 no pone la parada" "$(lanzadas)-$([ -e "$C/estado/STOP" ] || echo no)" 1-no
f estado; no_tiene "y arreglado, deja de salir" "$C/out" "salida 2"

caso tope r; pon r "$(issue 1 yo "modo: bien" factory:ready)"; hoy="$(date +%Y%m%d)"
mkdir -p "$C/estado/runs/yo-r-7-$hoy-000001" "$C/estado/runs/yo-r-8-20200101-000001"
echo 6 > "$C/estado/runs/yo-r-7-$hoy-000001/presupuesto"; : > "$C/estado/runs/yo-r-7-$hoy-000001/resultado.json"
echo '{"total_cost_usd":100}' > "$C/estado/runs/yo-r-8-20200101-000001/resultado.json"
f estado; tiene "una corrida sin coste cuenta como su presupuesto, y las de otro día no" "$C/out" "gasto declarado de hoy: 6 de 15"
FACTORY_DAILY_USD=6 f tick; ok "en el tope no lanza" "$(lanzadas)" 0; tiene "y lo dice" "$C/err" "6 USD de 6"
FACTORY_DAILY_USD=mucho f tick; ok "con un tope ilegible tampoco" "$(lanzadas)" 0
FACTORY_DAILY_USD=6.5 f tick; ok "por debajo, sí" "$(lanzadas)" 1

# ── triar ──
caso triaje r; pon r "$(issue 1 yo "clase: apta" -)" "$(issue 2 yo "clase: decision" -)" "$(issue 3 otro "clase: apta" -)" "$(issue 4 yo "clase: apta" factory:blocked)" "$(issue 5 yo "clase: resuelta" -)"
f tick; ok "sin cola, el tick tría" "$rc-$(lanzadas)-$(escribe_gh)" 0-1-0
J="$C/estado/triaje/yo-r.json"; RT="$(echo "$C"/estado/runs/triaje-yo-r-*)"
ok "solo las del dueño, sin etiqueta y pedidas" "$(jq -r 'keys | join(",")' "$J")" 1,2,5
tiene "en modo restringido" "$RT/args.txt" "--restricted"; tiene "y solo leyendo" "$RT/args.txt" "Read,Grep,Glob"
no_tiene "sin API key en el entorno" "$RT/env.txt" ANTHROPIC; ok "el checkout se borra" "$([ -e "$RT/src" ] || echo no)" no
ok "sin caracteres de control" "$(jq -r '."1".motivo' "$J" | grep -c $'\e')" 0
pon r "$(issue 1 yo "clase: decision" -)"; f tick; ok "como mucho uno cada 6 h por repo" "$(lanzadas)" 1
pon r "$(issue 1 yo "clase: apta" bug)" "$(issue 2 yo "clase: decision" - "<!-- exo-factory -->
La fábrica no pudo cerrar esta issue: x.")"
f triar yo/r; ok "ni una etiqueta ni un comentario de la fábrica la vuelven a clasificar" "$rc-$(lanzadas)" 4-1
pon r "$(issue 1 yo "clase: no-apta" -)" "$(issue 2 yo "clase: decision" - "sí, la azul")"
f triar yo/r; ok "editar el cuerpo o contestar, sí" "$rc-$(lanzadas)-$(jq -r '."1".clase' "$J")" 0-2-no-apta
tiene "la respuesta del dueño llega al triaje" "$(find "$C/estado/runs" -path "*triaje-*" -name prompt.md | sort | tail -n1)" "sí, la azul"
pon r "$(issue 6 yo "clase: apta" -)"; echo '[{"number":8,"title":"x","headRefName":"mia","isCrossRepository":false,"closingIssuesReferences":[{"number":6}]}]' > "$C/r/prs.json"
f triar yo/r; ok "con un PR abierto no se clasifica" "$rc-$(lanzadas)" 4-2
(flock 9; bash "$EXO/scripts/factory" triar yo/r 2> "$C/err" 9>&-; echo $? > "$C/rc") 9> "$C/estado/lock"
ok "con una corrida en marcha no tría" "$(cat "$C/rc")-$(lanzadas)" 4-2
caso lotes r; pon r "$(issue 1 yo "clase: apta" -)" "$(issue 2 yo "clase: apta" -)"
FACTORY_TRIAGE_N=1 f triar yo/r; tiene "por lotes, y dice cuántas quedan" "$C/err" "quedan 1"
FACTORY_TRIAGE_N=1 f triar yo/r; ok "el segundo lote no pisa el primero" "$(jq -r 'keys | join(",")' "$C/estado/triaje/yo-r.json")" 1,2
caso triaje-roto r; pon r "$(issue 1 yo "clase: apta" -)"; touch "$C/triaje-roto"; f tick
ok "un triaje roto no pone la parada" "$rc-$([ -e "$C/estado/STOP" ] || echo no)" 0-no
f estado; tiene "pero sale en averías" "$C/out" "yo/r, "; tiene "su gasto cuenta" "$C/out" "gasto declarado de hoy: 0.4 de 15"; tiene "y la issue sigue sin clasificar" "$C/out" "sin clasificar: 1"
rm "$C/triaje-roto"; f triar yo/r; f estado; no_tiene "y arreglado a mano, deja de salir" "$C/out" "no terminó bien"

# Un Ctrl-C le llega al script y no al agente, que `timeout` pone en otro grupo. Aquí va
# TERM: bash ignora INT si la suite se lanza en segundo plano.
caso triaje-parado r; pon r "$(issue 1 yo "clase: apta" -)"; touch "$C/triaje-lento"
set -m; bash "$EXO/scripts/factory" triar yo/r > "$C/out" 2> "$C/err" & tp=$!; set +m
for _ in $(seq 100); do [ -s "$C/vivo" ] && break; sleep 0.1; done
AG="$(cat "$C/vivo")"; ok "canario: el triador estaba vivo" "$(kill -0 "$AG" 2>/dev/null && echo si)" si
t0=$SECONDS; kill -TERM -- "-$tp"; wait "$tp"; rc=$?
ok "parar el triaje para también a su agente" "$rc-$([ $((SECONDS - t0)) -lt 5 ] && echo si)-$(kill -0 "$AG" 2>/dev/null || echo muerto)" 130-si-muerto

caso ociosa r; f tick; antes="$(wc -l < "$C/gh.log")"; f tick
ok "sin nada que hacer, el tick siguiente no vuelve a buscar qué clasificar" "$(($(wc -l < "$C/gh.log") - antes))" 2

# ── estado ──
caso estado r
g() { git -C "$C/semilla-r" "$@"; }
for n in 1 2 3; do
  g checkout -q -b "factory/issue-$n" main; echo "$n" > "$C/semilla-r/f$n"; [ "$n" != 1 ] || for i in $(seq 45); do echo "x = $i  # noqa"; done > "$C/semilla-r/a.py"; g add -A; g commit -qm "c$n"; g push -q "$C/remoto/yo/r.git" "factory/issue-$n"
done
pr() { jq -cn --argjson n "$1" --arg s "$(g rev-parse "factory/issue-$2")" --arg h "factory/issue-$2" --arg ci "$3" --arg b "$4" \
  '{number:$n,title:"PR \($n)",url:"u/\($n)",body:$b,additions:10,deletions:2,headRefName:$h,isCrossRepository:false,closingIssuesReferences:[],headRefOid:$s,ci:$ci}'; }
printf '%s\n' "$(pr 11 1 "pass t" $'## Cambio\n\n**No visto correr:** el móvil\ny la tele.\n\n## Supresiones y tests quitados\n\n- Supresiones nuevas: ninguna.')" \
  "$(pr 12 2 "fail lint" $'## No visto correr\n\nproducción\n\n## Otro\n\nruido')" "$(pr 13 3 "pass t" $'## Supresiones y tests quitados\n\n- Supresiones nuevas: ninguna.')" | jq -s . > "$C/r/prs.json"
pon r "$(issue 4 yo "clase: apta" -)" "$(issue 5 yo "clase: decision" -)" "$(issue 6 yo "clase: no-apta" -)" "$(issue 7 yo "clase: resuelta" -)" \
  "$(issue 8 yo x factory:blocked "La fábrica no pudo cerrar esta issue: falta elegir el color.")" "$(issue 9 yo x factory:running)"
f triar yo/r; : > "$C/gh.log"; f estado
ok "estado no escribe en GitHub" "$rc-$(escribe_gh)" 0-0
tiene "sin PR decididos lo dice" "$C/out" "ÚLTIMOS PR DECIDIDOS (0 de 20)"
plano="$C/plano"; tr -s '\n ' ' ' < "$C/out" > "$plano"
tiene "el PR bueno" "$plano" "#11 PR 11 (+10 −2) u/11 CI verde y sin conflictos supresiones y tests quitados: 45 - \`a.py:1\`"
tiene "lo que falta por ver, en línea" "$plano" "el móvil y la tele."; tiene "y como apartado" "$plano" "falta por ver: producción #13"
tiene "el malo dice por qué" "$plano" "NO se puede mergear: CI roja (lint)"
tiene "la pregunta de la decisión" "$plano" "#5 título 5 ¿pregunta-5?"; tiene "y el motivo de la bloqueada" "$plano" "bloqueada: falta elegir el color."
tiene "las aptas" "$plano" "#4 título 4 motivo-4"; tiene "la no-apta" "$plano" "no-apta #6"; tiene "la resuelta, con su sitio" "$plano" "motivo-7 [31m (a.py:3)"
tiene "la corrida muerta" "$plano" "#9 sigue en factory:running"
ok "por orden" "$(grep -oE 'PARA MERGEAR|TE PREGUNTAN|PARA FIRMAR|Averías' "$C/out" | paste -sd,)" "PARA MERGEAR,TE PREGUNTAN,PARA FIRMAR,Averías"
no_tiene "exo al día" "$C/out" "scripts viejos"
# Las órdenes montadas se pegan tal cual: aquí se ejecutan, con una ruta con espacio.
sed -n '/Mergear los que pasan/{n;p}' "$C/out" > "$C/mergear"; tiene "solo los que pasan" "$C/mergear" " 11:"; no_tiene "sin el rojo" "$C/mergear" " 12:"; tiene "todos los que pasan" "$C/mergear" " 13:"
TANDA_MAX=1 TANDA_PAUSA=1 bash "$C/mergear" > "$C/m.out" 2>&1; tiene "la orden de mergear llega hasta gh" "$C/gh.log" "pr merge 11 --merge --match-head-commit"
sed -n '/Firmar (/{n;p}' "$C/out" > "$C/firmar"; bash "$C/firmar" > "$C/f.out" 2>&1; ok "la orden de firmar funciona" "$(cat "$C/f.out")" "firmada la #4"
git clone -q "$T/exo.git" "$T/otro"; git -C "$T/otro" commit -q --allow-empty -m nuevo; git -C "$T/otro" push -q origin main
f estado; tiene "exo atrasado se dice" "$C/out" "scripts viejos"
touch "$C/r/caido"; f estado; ok "si gh no contesta, sale 1" "$rc" 1; tiene "y lo dice" "$C/out" "gh no pudo leer yo/r"

# ── firmar ──
caso firmar r; pon r "$(issue 1 yo x bug)" "$(issue 2 yo x factory:blocked)" "$(issue 3 otro x -)" "$(issue 4 yo x - | jq -c '.state="CLOSED"')" "$(issue 5 yo x - | jq -c '.url="x/pull/5"')" "$(issue 6 yo x factory:running)"
f firmar yo/r 1 2; ok "firma" "$rc" 0; tiene "una limpia" "$C/gh.log" "issue edit 1 -R yo/r --add-label factory:ready"
tiene "a la bloqueada le quita la otra etiqueta" "$C/gh.log" "issue edit 2 -R yo/r --add-label factory:ready --remove-label factory:blocked"
for n in 3 4 5 6 99; do : > "$C/gh.log"; f firmar yo/r 1 $n; ok "la $n no se firma, ni las de su lista" "$rc-$(escribe_gh)" 2-0; done
for a in "firmar yo/r" "firmar r 1" "firmar yo/r uno" "triar" "triar r" "estado x" "loquesea" ""; do
  # shellcheck disable=SC2086 # se parte a propósito: es una línea de órdenes
  f $a; ok "«$a» es error de uso" "$rc-$(lanzadas)" 2-0
done
echo "no es un repo" >> "$HOME/.config/exo-factory/repos"; f tick; ok "una config mala para" "$rc-$(lanzadas)" 2-0; tiene "y dice la línea" "$C/err" "«no es un repo»"

# ── instalar ──
caso instalar r; U="$HOME/.config/systemd/user"; PATH="$PATH:/con espacio/100%" f instalar
ok "instala" "$rc" 0; tiene "y enciende el timer" "$C/systemctl.log" "--user enable --now exo-factory.timer"
tiene "la orden va entre comillas" "$U/exo-factory.service" "ExecStart=\"$EXO/scripts/factory\" tick"; tiene "el PATH, con el % escapado" "$U/exo-factory.service" '/con espacio/100%%"'
tiene "dice cómo ver lo que hace, avisos del despachador incluidos" "$C/out" "journalctl --user -t factory"
tiene "tiempo para devolver la etiqueta" "$U/exo-factory.service" "TimeoutStopSec=180"; tiene "cada 15 minutos" "$U/exo-factory.timer" "OnCalendar=*:0/15"
if command -v systemd-analyze > /dev/null; then
  sed "s#^ExecStart=\"$EXO/scripts/factory\"#ExecStart=\"$(command -v true)\"#" "$U/exo-factory.service" > "$C/exo-factory.service"; cp "$U/exo-factory.timer" "$C/"
  ok "systemd entiende las unidades" "$(systemd-analyze --user verify "$C/exo-factory.service" "$C/exo-factory.timer" 2>&1 | grep -c exo-factory)" 0
fi
f desinstalar; ok "desinstala" "$rc-$(find "$U" -name 'exo-factory*' | wc -l | tr -d ' ')" 0-0; tiene "y apaga el timer" "$C/systemctl.log" "--user disable --now exo-factory.timer"
git -C "$EXO" worktree add -q "$T/wt"; : > "$C/systemctl.log"
bash "$T/wt/scripts/factory" instalar > "$C/out" 2> "$C/err"; ok "desde un worktree se niega" "$?-$(wc -l < "$C/systemctl.log" | tr -d ' ')" 2-0; tiene "y dice desde dónde" "$C/err" "checkout principal"
rm "$HOME/.config/exo-factory/repos"; f instalar; ok "sin repos se niega" "$rc" 2; tiene "y dice qué falta" "$C/err" "exo-factory/repos"

# ── opciones: una decisión construida como un PR en borrador por opción ──
caso opciones r
OPS=("$(issue 1 yo $'clase: decision\nopciones: a,b,c' -)" "$(issue 2 yo "clase: decision" -)" "$(issue 3 yo "clase: apta" -)" "$(issue 4 yo $'clase: decision\nopciones: a' -)"
  "$(issue 5 yo $'clase: decision\nopciones: a,b,c,d' -)" "$(issue 6 yo $'clase: decision\nopciones: a,a' -)" "$(issue 7 otro $'clase: decision\nopciones: a,b' -)"
  "$(issue 8 yo $'clase: decision\nopciones: a,b' - | jq -c '.state="CLOSED"')")
pon r "${OPS[@]}"; f triar yo/r; J="$C/estado/triaje/yo-r.json"; D1="$C/estado/opciones/yo-r-1"
ok "el triaje guarda las opciones, sin caracteres de control" "$(jq -r '."1".opciones | map("\(.id)=\(.titulo)/\(.renuncia)") | join(",")' "$J")" "a=titulo-a [31m/renuncia-a,b=titulo-b [31m/renuncia-b,c=titulo-c [31m/renuncia-c"
ok "con una, con cuatro o con ids repetidos no hay opciones" "$(jq -c '[."4", ."5", ."6" | .opciones]' "$J")" "[null,null,null]"
ok "canario: esas tres sí se clasificaron" "$(jq -r '[."4", ."5", ."6" | .clase] | join(",")' "$J")" "decision,decision,decision"
: > "$C/gh.log"
for n in 3 2 4 7 8 99; do
  f opciones yo/r $n; ok "la $n no se construye por opciones, y no queda nada escrito" "$rc-$(escribe_gh)-$(find "$C/estado/opciones" -type f 2>/dev/null | wc -l | tr -d ' ')" 2-0-0
  tiene "y dice que es por ella" "$C/err" "la #$n no se puede construir por opciones"
done
pon r "$(issue 1 yo $'clase: decision\nopciones: a,b,c\neditada después' -)"; f opciones yo/r 1
ok "con el triaje caducado tampoco" "$rc-$(escribe_gh)-$(find "$C/estado/opciones" -type f 2>/dev/null | wc -l | tr -d ' ')" 2-0-0; tiene "y lo dice" "$C/err" "triaje vigente"
f opciones yo/r; tiene "sin número es error de uso" "$C/err" "uso: factory opciones"
pon r "${OPS[@]}"; f opciones yo/r 1
ok "opciones congela el plan" "$rc-$(jq -r '"\(.numero) \(.pregunta) \(.opciones | map(.id) | join(""))"' "$D1/plan.json")" "0-1 ¿pregunta-1? abc"
tiene "y pone la etiqueta" "$C/gh.log" "issue edit 1 -R yo/r --add-label factory:options"; ok "sin firmarla para la cola" "$(grep -c 'factory:ready' "$C/gh.log")" 0
tiene "enseña las opciones" "$C/out" "b) titulo-b"; tiene "y el peor caso" "$C/out" "18 USD"
f opciones yo/r 1; ok "un juego ya pedido no se pisa" "$rc-$(grep -c 'issue edit' "$C/gh.log")" 2-1
pon r "$(issue 1 yo $'clase: decision\nopciones: a,b,c' factory:options)"; sin_triaje r
f tick; f tick; f tick
ok "tres ticks, tres corridas, una opción cada una" "$(lanzadas)-$(find "$C/estado/runs" -maxdepth 1 -name 'yo-r-1-opt-*' | sed 's/.*-opt-\(.\)-.*/\1/' | sort | paste -sd,)" "4-a,b,c"
ok "tres borradores y una tabla" "$(grep -c '^pr create .* --draft ' "$C/gh.log")-$(grep -c '^issue comment' "$C/gh.log")" 3-1
ok "con el presupuesto del tick" "$(grep -A1 -x -- --max-budget-usd "$(echo "$C"/estado/runs/yo-r-1-opt-a-*/args.txt)" | tail -n1)" 6
f tick; ok "el cuarto no lanza nada ni repite la tabla" "$(lanzadas)-$(grep -c '^issue comment' "$C/gh.log")" 4-1
f estado; tiene "las corridas de opciones cuentan en el gasto de hoy" "$C/out" "gasto declarado de hoy: 4.75 de 15"

caso opciones-tope r; pon r "$(issue 1 yo $'clase: decision\nopciones: a,b' -)"; f triar yo/r; f opciones yo/r 1
pon r "$(issue 1 yo $'clase: decision\nopciones: a,b' factory:options)"; sin_triaje r
FACTORY_DAILY_USD=1.5 f tick; FACTORY_DAILY_USD=1.5 f tick
ok "en el tope a mitad de un juego no lanza ni publica la tabla" "$(lanzadas)-$(grep -c '^issue comment' "$C/gh.log")" 2-0
tiene "y lo dice" "$C/err" "USD de 1.5"
f tick; ok "con tope sigue por la que falta, y la tabla sale" "$(lanzadas)-$(find "$C/estado/runs" -maxdepth 1 -name 'yo-r-1-opt-b-*' | wc -l | tr -d ' ')-$(grep -c '^issue comment' "$C/gh.log")" 3-1-1
f tick; ok "una sola vez" "$(lanzadas)-$(grep -c '^issue comment' "$C/gh.log")" 3-1

# Mergear un borrador ES la decisión: nunca va en la orden de mergear por lotes.
caso estado-opciones r
for n in 1 5-opt-a 5-opt-b; do g checkout -q -b "factory/issue-$n" main; echo "$n" > "$C/semilla-r/f$n"; g add -A; g commit -qm "c$n"; g push -q "$C/remoto/yo/r.git" "factory/issue-$n"; done
printf '%s\n' "$(pr 11 1 "pass t" x)" "$(pr 21 5-opt-a "pass t" x)" "$(pr 22 5-opt-b "pass t" x)" | jq -s . > "$C/r/prs.json"
pon r "$(issue 5 yo $'clase: decision\nopciones: a,b' factory:options)" "$(issue 6 yo $'clase: decision\nopciones: a,b' -)"
f triar yo/r; : > "$C/gh.log"; f estado; ok "estado sigue sin escribir en GitHub" "$rc-$(escribe_gh)" 0-0
sed -n '/Mergear los que pasan/{n;p}' "$C/out" > "$C/mergear"; tiene "canario: el PR normal sí se monta para mergear" "$C/mergear" " 11:"
no_tiene "un borrador de opción no se monta para mergear" "$C/mergear" " 21:"; no_tiene "ni el otro" "$C/mergear" " 22:"
ok "ni salen en PARA MERGEAR" "$(sed -n '/^PARA MERGEAR/,/^PARA DECIDIR/p' "$C/out" | grep -c 'PR 2[12]')" 0
plano="$C/plano"; tr -s '\n ' ' ' < "$C/out" > "$plano"
tiene "salen en PARA DECIDIR, por issue" "$plano" "PARA DECIDIR #5, 2 borradores: A #21 PR 21 (+10 −2) u/21 B #22 PR 22 (+10 −2) u/22"
tiene "TE PREGUNTAN enseña las opciones" "$plano" "#6 título 6 ¿pregunta-6? a) titulo-a [31m; renuncia: renuncia-a b) titulo-b"
sed -n '/Verlas construidas/{n;p}' "$C/out" > "$C/opciones"; bash "$C/opciones" > "$C/o.out" 2>&1
tiene "la orden de opciones montada funciona" "$C/gh.log" "issue edit 6 -R yo/r --add-label factory:options"

# Cerrada la issue (mergeaste una, o ninguna), la fábrica recoge los borradores que queden.
caso recoger r; sin_triaje r; D5="$C/estado/opciones/yo-r-5"; mkdir -p "$D5" "$C/estado/opciones/yo-r-2-5"
echo '{"numero":5,"pregunta":"¿p?","opciones":[{"id":"a"},{"id":"b"}]}' > "$D5/plan.json"; cp "$D5/plan.json" "$C/estado/opciones/yo-r-2-5/"; touch "$D5/tabla.publicada"
echo '{"estado":"pr","sha":"aaa"}' > "$D5/a.json"; echo '{"estado":"pr","sha":"bbb"}' > "$D5/b.json"
jq -n '[[21,"factory/issue-5-opt-a","aaa"],[22,"factory/issue-5-opt-b","movida"],[23,"factory/issue-7","ccc"],[24,"factory/issue-55-opt-a","ddd"]]
  | map({number:.[0],headRefName:.[1],headRefOid:.[2],isCrossRepository:false,closingIssuesReferences:[]})' > "$C/r/prs.json"
pon r "$(issue 5 yo x factory:options)"
f tick; ok "con la issue abierta no cierra nada" "$(grep -c '^pr close' "$C/gh.log")" 0
pon r "$(issue 5 yo x factory:options | jq -c '.state="CLOSED"')"
f parar me voy; f tick; ok "con una parada tampoco" "$(grep -c '^pr close' "$C/gh.log")" 0; f seguir
f tick
tiene "cerrada la issue, cierra el borrador y borra su rama" "$C/gh.log" "pr close 21 -R yo/r --delete-branch"
tiene "si la rama se movió, la deja" "$C/gh.log" "pr close 22 -R yo/r --comment"
ok "solo los borradores de esa issue" "$(grep -c '^pr close' "$C/gh.log")" 2
f tick; ok "y una sola vez" "$(grep -c '^pr close' "$C/gh.log")-$([ -e "$D5/cerrada" ] && echo si)" 2-si

# ── Lo que encontró la revisión ──
juego5() { # un juego de la #5 con sus dos borradores abiertos, como en `recoger`
  D5="$C/estado/opciones/yo-r-5"; mkdir -p "$D5"; touch "$D5/tabla.publicada"
  echo '{"numero":5,"pregunta":"¿p?","opciones":[{"id":"a","titulo":"ta","renuncia":"ra"},{"id":"b","titulo":"tb","renuncia":"rb"}]}' > "$D5/plan.json"
  echo '{"estado":"pr","sha":"aaa"}' > "$D5/a.json"; echo '{"estado":"pr","sha":"bbb"}' > "$D5/b.json"
  jq -n '[[21,"factory/issue-5-opt-a","aaa"],[22,"factory/issue-5-opt-b","bbb"]] | map({number:.[0],headRefName:.[1],headRefOid:.[2],isCrossRepository:false,closingIssuesReferences:[]})' > "$C/r/prs.json"
  pon r "$(issue 5 yo x factory:options | jq -c '.state="CLOSED"')"
}
# Lo que no se pudo cerrar o leer no se da por recogido.
caso recoger-mal r; sin_triaje r; juego5; touch "$C/cerrar-roto"
f tick; ok "si gh no cierra un borrador, el juego no se da por recogido" "$(grep -c '^pr close' "$C/gh.log")-$([ -e "$D5/cerrada" ] || echo no)" 2-no
rm "$C/cerrar-roto"; touch "$C/prs-basura"; f tick
ok "ni si la lista de PRs no se entiende" "$(grep -c '^pr close' "$C/gh.log")-$([ -e "$D5/cerrada" ] || echo no)" 2-no; tiene "y lo dice" "$C/err" "no entiendo los PRs"
rm "$C/prs-basura"; f tick; ok "cuando se puede, sí" "$(grep -c '^pr close' "$C/gh.log")-$([ -e "$D5/cerrada" ] && echo si)" 4-si

# Un borrador que no se abre para el juego, sale en averías y no gasta otra corrida.
caso opcion-sin-pr r; sin_triaje r; pon r "$(issue 1 yo x factory:options)"; mkdir -p "$C/estado/opciones/yo-r-1"; touch "$C/pr-roto"
echo '{"numero":1,"pregunta":"¿p?","opciones":[{"id":"a","titulo":"ta","renuncia":"ra"},{"id":"b","titulo":"tb","renuncia":"rb"}]}' > "$C/estado/opciones/yo-r-1/plan.json"
f tick; f tick; ok "el tick siguiente no construye nada más" "$(lanzadas)-$(grep -c '^pr create' "$C/gh.log")" 1-4
f estado; tiene "y estado dice por qué está parado" "$C/out" "no se pudo abrir su PR en borrador"
tiene "una firmada sin borradores se ve en PARA DECIDIR" "$C/out" "#1 título 1: opciones firmadas, aún sin borradores"

# Ensayo (FACTORY_SIN_PUBLICAR=1) en scripts/factory: ni escribe en GitHub ni lanza corridas, y su estado no sirve a una real.
caso ensayo r; pon r "$(issue 1 yo $'clase: decision\nopciones: a,b' -)" "$(issue 2 yo "modo: bien" factory:ready)"
export FACTORY_SIN_PUBLICAR=1
f triar yo/r; f opciones yo/r 1
ok "ensayo: opciones congela el plan sin tocar GitHub" "$rc-$(escribe_gh)-$([ -s "$C/estado/opciones/yo-r-1/plan.json" ] && echo si)" 0-0-si
tiene "y apunta lo que habría hecho" "$C/estado/gh-no-hecho.log" "gh issue edit 1 -R yo/r --add-label factory:options"
f firmar yo/r 2; ok "ensayo: firmar tampoco escribe" "$rc-$(escribe_gh)" 0-0; tiene "y lo apunta" "$C/estado/gh-no-hecho.log" "gh issue edit 2 -R yo/r --add-label factory:ready"
sin_triaje r; f tick; ok "ensayo: el tick no lanza corridas" "$rc-$(lanzadas)" 0-1; tiene "y lo dice" "$C/err" "es un ensayo"
juego5; f tick; ok "ensayo: recoger no cierra ni da por recogido" "$(escribe_gh)-$([ -e "$D5/cerrada" ] || echo no)" 0-no
tiene "dice lo que cerraría" "$C/err" "cerraría el borrador #21"
unset FACTORY_SIN_PUBLICAR
pon r "$(issue 2 yo "modo: bien" factory:ready)"; f tick; ok "una corrida real no entra en el estado de un ensayo" "$rc-$(lanzadas)" 2-1; tiene "y lo dice" "$C/err" "es de un ensayo"
caso ensayo-en-real r; pon r "$(issue 2 yo "modo: bien" factory:ready)"; sin_triaje r; f tick
FACTORY_SIN_PUBLICAR=1 f firmar yo/r 2; ok "un ensayo no entra en un estado real" "$rc-$([ -e "$C/estado/ENSAYO" ] || echo no)-$([ -e "$C/estado/gh-no-hecho.log" ] || echo no)" 2-no-no

# Un remoto que acepta y no contesta no deja al triaje esperando con el lock.
caso mudo r; pon r "$(issue 1 yo "clase: apta" -)"
python3 -c 'import socket,time; s=socket.socket(); s.bind(("127.0.0.1",0)); s.listen(); print(s.getsockname()[1],flush=True); time.sleep(60)' > "$C/puerto" & mudo=$!
for _ in $(seq 50); do [ -s "$C/puerto" ] && break; sleep 0.1; done
t0=$SECONDS; FACTORY_REMOTE_BASE="http://127.0.0.1:$(cat "$C/puerto")" FACTORY_NET_TIMEOUT=1s timeout 12 bash "$EXO/scripts/factory" triar yo/r > "$C/out" 2> "$C/err"; rc=$?
ok "un remoto mudo no se queda con el triaje ni con el lock" "$rc-$([ $((SECONDS - t0)) -lt 10 ] && echo si)-$(flock -n "$C/estado/lock" true && echo libre)" 2-si-libre
kill "$mudo"; wait "$mudo" 2>/dev/null

# ── Cuántos PR de la fábrica se mergearon sin tocar ──
caso historial r; sin_triaje r; f estado # con el espejo ya hecho: lo que pase después le falta
rama() { g checkout -q -b "factory/issue-$1" "${2:-main}"; echo "$1" > "$C/semilla-r/f$1"; g add -A; g commit -qm "c$1"; g push -q "$C/remoto/yo/r.git" "factory/issue-$1"; }
decidido() { # decidido <pr> <issue> <estado> [entregado]: PR ya cerrado, con la rama borrada como tras un merge
  local h; h="$(g rev-parse "factory/issue-$2")"; g push -q "$C/remoto/yo/r.git" "$h:refs/pull/$1/head"; git -C "$C/remoto/yo/r.git" update-ref -d "refs/heads/factory/issue-$2"
  jq -cn --argjson n "$1" --arg b "factory/issue-$2" --arg s "$3" --arg h "$h" '{number:$n,state:$s,headRefName:$b,headRefOid:$h,url:"u/\($n)",isCrossRepository:false}' >> "$C/todos"
  [ -z "${4:-}" ] || { mkdir -p "$C/estado/runs/yo-r-$2-20260101-000001"; jq -nc --arg u "u/$1" --arg s "$4" '{url:$u,sha:$s}' > "$C/estado/runs/yo-r-$2-20260101-000001/pr.json"; }
}
punta() { g rev-parse "factory/issue-$1"; }
rama 1; decidido 11 1 MERGED "$(punta 1)"
rama 2; E2="$(punta 2)"; g commit -q --allow-empty -m retoque; decidido 12 2 MERGED "$E2"
rama 3; decidido 13 3 CLOSED "$(punta 3)"; rama 4; decidido 14 4 MERGED
# La 5, puesta al día con una principal que el espejo no conoce; la 6, igual pero con un cambio colado; la 7, con otra rama dentro.
rama 5; rama 6; rama 7; rama 8; g checkout -q main; echo m > "$C/semilla-r/m"; g add -A; g commit -qm avanza; g push -q "$C/remoto/yo/r.git" main
E5="$(punta 5)"; g checkout -q factory/issue-5; g merge -q --no-edit main; decidido 15 5 MERGED "$E5"
E6="$(punta 6)"; g checkout -q factory/issue-6; g merge -q --no-commit main > /dev/null; echo colado > "$C/semilla-r/f6"; g add -A; g commit -qm "Merge main"; decidido 16 6 MERGED "$E6"
E7="$(punta 7)"; g checkout -q -b otra main; echo o > "$C/semilla-r/o"; g add -A; g commit -qm otra; g checkout -q factory/issue-7; g merge -q --no-edit otra; decidido 17 7 MERGED "$E7"
g checkout -q main; g merge -q --no-ff --no-edit factory/issue-7; g push -q "$C/remoto/yo/r.git" main
decidido 18 8 OPEN "$(punta 8)"; decidido 19 8 MERGED 0123456789012345678901234567890123456789
jq -s '. + [{number:20,state:"CLOSED",headRefName:"factory/issue-9-opt-a",headRefOid:"x",url:"u/20",isCrossRepository:false},{number:21,state:"MERGED",headRefName:"mia",headRefOid:"x",url:"u/21",isCrossRepository:false}]' "$C/todos" > "$C/r/todos.json"
mkdir -p "$C/estado/runs/yo-r-90-20260101-000001"; echo '{"url":' > "$C/estado/runs/yo-r-90-20260101-000001/pr.json"
: > "$C/gh.log"; f estado
tiene "cuenta los PR por lo que pasó con lo entregado" "$C/out" "ÚLTIMOS PR DECIDIDOS (8 de 20): 2 mergeados tal cual, 3 mergeados con retoques, 1 cerrados sin merge; aparte, 2 sin poder saber qué se entregó"
ok "y sigue sin escribir en GitHub" "$rc-$(escribe_gh)" 0-0
f estado; tiene "repetido, da lo mismo" "$C/out" "2 mergeados tal cual, 3 mergeados"
jq '[range(100; 125) as $n | .[0] + {number: $n, closedAt: "2026-02-01"}] + map(.closedAt = "2026-01-01") + [.[0] + {number: 5, state: "CLOSED", closedAt: "2026-03-01"}]' "$C/r/todos.json" > "$C/muchos" && mv "$C/muchos" "$C/r/todos.json"; f estado
tiene "solo los 20 últimos, por cuándo se decidieron" "$C/out" "(20 de 20): 19 mergeados tal cual, 0 mergeados con retoques, 1 cerrados"
touch "$C/r/colgado"; t0=$SECONDS; FACTORY_NET_TIMEOUT=0.5s f estado
ok "una llamada colgada no para el resumen" "$rc-$([ $((SECONDS - t0)) -lt 10 ] && echo si)" 0-si; tiene "y lo dice" "$C/out" "ÚLTIMOS PR DECIDIDOS: gh no pudo leerlos"

echo "test-factory: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
