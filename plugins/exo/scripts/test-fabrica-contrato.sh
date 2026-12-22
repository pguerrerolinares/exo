#!/usr/bin/env bash
# Contrato de exo:factory recorrido como lo recorre quien lo instala: los Workflows copiados fuera del
# plugin (como manda campana.md), plan → build encadenados con el jq del documento, Límites y evaluador
# idénticos en agentes.md y en los prompts capturados, hook sin doctrina de ejecutor y documento sin
# referencias rotas. Cada comprobación se demuestra con un mutante que debe ponerla en rojo.
# Sin node: SKIP (exit 0); EXO_REQUIRE_NODE=1 lo convierte en fallo.
# FABRICA_SKILL_DIR apunta a otra copia del skill; REFLEX_INJECT_PROFILES, a otros perfiles del hook.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$SCRIPT_DIR/../../.." && pwd)"
SKILL="${FABRICA_SKILL_DIR:-$REPO/plugins/exo/skills/factory}"
PROFILES="${REFLEX_INJECT_PROFILES:-$SCRIPT_DIR/inject-profiles.json}"
DATA="$SCRIPT_DIR/testdata/fabrica"
SANDBOX="$DATA/sandbox.mjs"

if ! command -v node >/dev/null 2>&1; then
  echo "SKIP: node no está en PATH"
  [ "${EXO_REQUIRE_NODE:-}" = 1 ] && exit 1
  exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
export HOME="$TMP/home" XDG_CONFIG_HOME="$TMP/xdg/config" XDG_STATE_HOME="$TMP/xdg/state" XDG_DATA_HOME="$TMP/xdg/data"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_STATE_HOME" "$XDG_DATA_HOME"

PASS=0
FAIL=0
ok()   { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s\n' "$1"; FAIL=$((FAIL+1)); }

nuevo_dir() { mktemp -d "$TMP/wXXXXXX"; }

colapsa() { tr '\n' ' ' | tr -s '[:space:]' ' ' | sed 's/^ //; s/ $//'; }

# Cada chk_* imprime una línea por incumplimiento y devuelve 1 si hubo alguno.

# sandbox <dir-scratchpad> <script> <salida> [args del sandbox...]: el script corre desde una copia fuera del plugin.
sandbox() {
  local dir="$1" script="$2" out="$3"; shift 3
  node "$SANDBOX" "$dir/$script" "$@" >"$out" 2>"$out.err"
}

# Bloque de código que sigue a «`[LÍMITES]` en todos» en agentes.md, espacios colapsados.
bloque_limites() { # agentes.md
  awk '/^`\[LÍMITES\]` en todos/ {on=1; next} on && /^```/ {if (dentro) exit; dentro=1; next} on && dentro {print}' "$1" | colapsa
}

# Labels de $1 (JSON del sandbox) que casan con regex $2 y cuyo prompt colapsado no contiene $3.
sin_texto() { # salida regex texto
  jq -r --arg re "$2" --arg t "$3" '
    .prompts[] | select(.label | test($re))
    | select((.prompt | gsub("\\s+"; " ")) | contains($t) | not) | .label' "$1"
}

EJEC='^(tarea|integrar|arreglo|rediseño|checks):'
ARGS_PLAN="$(cat "$DATA/args-plan.json")"

# Guion de plan.js con tres tareas en dos olas y tres escenarios, para que lo que plan entrega encaje con build-verde.
guion_plan() {
  jq -n '{
    planner: {objetivo_version: "obj", apuesta: "ap", receta: "rec",
      tareas: [{id:"T1",titulo:"t",brief:"b",ficheros:["f"],hecho:"h",ola:1},
               {id:"T2",titulo:"t",brief:"b",ficheros:["f"],hecho:"h",ola:1},
               {id:"T3",titulo:"t",brief:"b",ficheros:["f"],hecho:"h",ola:2}],
      escenarios: [range(1;4) | {id:"e\(.)",historia:"h",pasos:["p"],se_cumple_si:"s"}]},
    deductivo: {mas_debil:"m",prueba:"p",resultado_prueba:"r",cambios:[],tareas_nuevas:[],escenarios:[]}}'
}

# Guion de build.js en el que e2 cae, se arregla, vuelve a caer y se rediseña (a partir del guion verde).
guion_reincide() { # build-verde.json
  jq '.["evaluador:1"] as $e
    | def rojo(c): $e | .commit = c | .resultados |= map(if .id == "e2" then .pasa = false | .fallo = "falla e2" else . end);
    . + {"evaluador:1": rojo("c1"),
         "arreglo:1": {estado:"hecho",resumen:"arreglo",commits:["c2"]},
         "evaluador:2": rojo("c2"),
         "rediseño:2": {estado:"hecho",resumen:"rediseño",commits:["c3"],invariante:"inv"},
         "evaluador:3": ($e | .commit = "c3")}' "$1"
}

# --- a/b: plan → build desde una copia fuera del plugin, con el jq de campana.md
chk_cadena() { # skill-dir
  local sk="$1" w scratch expr f ns=0
  w="$(nuevo_dir)"; scratch="$w/scratchpad"; mkdir -p "$scratch"
  cp "$sk"/workflows/*.js "$scratch/"
  guion_plan >"$w/guion-plan.json"
  if ! sandbox "$scratch" plan.js "$w/plan.json" --args "$ARGS_PLAN" --guion "$w/guion-plan.json"; then
    echo "plan.js no termina desde el scratchpad: $(jq -r '.error' "$w/plan.json" 2>/dev/null)"; return 1
  fi
  expr="$(grep -m1 "jq '(\.result // \.)" "$sk/campana.md" | sed "s/^[^']*'//; s/'[^']*\$//")"
  if [ -z "$expr" ]; then echo "campana.md perdió el comando jq de guardado («jq '(.result // .)…'»)"; return 1; fi
  jq '.result' "$w/plan.json" >"$w/f-plano.json"
  jq '{result: .result}' "$w/plan.json" >"$w/f-result.json"
  jq '{result: (.result | tojson)}' "$w/plan.json" >"$w/f-string.json"
  for f in plano result string; do
    jq -c "$expr" "$w/f-$f.json" >"$w/g-$f.json" 2>"$w/g-$f.err" || { echo "el jq de campana.md falla con la forma $f: $(head -c 200 "$w/g-$f.err")"; ns=1; }
  done
  [ "$ns" = 0 ] || return 1
  local campo
  for campo in .plan .escenarios .build; do
    for f in result string; do
      [ "$(jq -c "$campo" "$w/g-plano.json")" = "$(jq -c "$campo" "$w/g-$f.json")" ] || { echo "el jq de campana.md da distinto $campo con la forma $f que con el objeto plano"; ns=1; }
    done
  done
  [ "$(jq '.plan.tareas | length' "$w/g-plano.json")" = 3 ] && [ "$(jq '.build.ids | length' "$w/g-plano.json")" = 3 ] \
    || { echo "el jq de campana.md no entrega 3 tareas y 3 ids: $(jq -c '.build' "$w/g-plano.json")"; ns=1; }
  [ "$ns" = 0 ] || return 1

  local args
  args="$(jq -c --slurpfile r "$w/g-plano.json" '. + $r[0].build' "$DATA/args-build.json")"
  guion_reincide "$DATA/build-verde.json" >"$w/guion-reincide.json"
  sandbox "$scratch" build.js "$w/verde.json" --args "$args" --guion "$DATA/build-verde.json" || { echo "build.js (verde) no termina: $(jq -r '.error' "$w/verde.json")"; return 1; }
  sandbox "$scratch" build.js "$w/reincide.json" --args "$args" --guion "$w/guion-reincide.json" || { echo "build.js (reincide) no termina: $(jq -r '.error' "$w/reincide.json")"; return 1; }
  [ "$(jq -c '.result | [.mergeable, .commit_evaluado, .pasan, .total, (.continuar | type)]' "$w/verde.json")" = '[true,"c1",3,3,"object"]' ] \
    || { echo "build.js verde: $(jq -c '.result | [.mergeable, .commit_evaluado, .pasan, .total, (.continuar | type)]' "$w/verde.json")"; ns=1; }
  [ "$(jq -c '.result | [.mergeable, .commit_evaluado, .pasan, .total, (.continuar | type)]' "$w/reincide.json")" = '[true,"c3",3,3,"object"]' ] \
    || { echo "build.js reincide: $(jq -c '.result | [.mergeable, .commit_evaluado, .pasan, .total, (.continuar | type)]' "$w/reincide.json")"; ns=1; }
  jq -r '.prompts[].label' "$w/reincide.json" | grep -qxF 'rediseño:2' || { echo "el guion de reincidencia no llegó a rediseño:2"; ns=1; }
  [ "$ns" = 0 ]
}

# --- c/d: Límites y evaluador, idénticos entre agentes.md y los prompts capturados
capturas() { # skill-dir → deja $W/{plan,build}.json y $W/scratch
  local sk="$1"
  W="$(nuevo_dir)"; mkdir -p "$W/scratchpad"; cp "$sk"/workflows/*.js "$W/scratchpad/"
  guion_plan >"$W/guion-plan.json"
  guion_reincide "$DATA/build-verde.json" >"$W/guion-reincide.json"
  sandbox "$W/scratchpad" plan.js "$W/plan.json" --args "$ARGS_PLAN" --guion "$W/guion-plan.json" || { echo "plan.js no termina: $(jq -r '.error' "$W/plan.json" 2>/dev/null)"; return 1; }
  sandbox "$W/scratchpad" build.js "$W/build.json" --args "$(cat "$DATA/args-build.json")" --guion "$W/guion-reincide.json" || { echo "build.js no termina: $(jq -r '.error' "$W/build.json" 2>/dev/null)"; return 1; }
}

chk_limites() { # skill-dir
  local sk="$1" lim s l ej palabra malo=0 n
  capturas "$sk" || return 1
  lim="$(bloque_limites "$sk/agentes.md")"
  [ -n "$lim" ] || { echo "agentes.md: no encuentro el bloque que sigue a «[LÍMITES] en todos»"; return 1; }
  for s in plan build; do
    n="$(jq '[.prompts[] | select(.label | test("'"$EJEC"'") | not)] | length' "$W/$s.json")"
    [ "$n" -gt 0 ] || { echo "$s.js: ningún prompt de agente que no construya; la comprobación sería vacua"; malo=1; }
    for l in $(sin_texto "$W/$s.json" '^' "$lim" | grep -vE "$EJEC"); do
      echo "$s.js $l: no lleva el bloque Límites de agentes.md"; malo=1
    done
  done
  n="$(jq '[.prompts[] | select(.label | test("'"$EJEC"'"))] | length' "$W/build.json")"
  [ "$n" -gt 0 ] || { echo "build.js: ningún prompt de ejecutor; la comprobación sería vacua"; malo=1; }
  for l in $(jq -r --arg re "$EJEC" '.prompts[] | select(.label | test($re)) | .label' "$W/build.json"); do
    ej="$(jq -r --arg l "$l" '.prompts[] | select(.label == $l) | .prompt' "$W/build.json" | grep -m1 'Límites de ejecutor:' | sed 's/.*\(Límites de ejecutor:\)/\1/')"
    [ -n "$ej" ] || { echo "build.js $l: sin «Límites de ejecutor:»"; malo=1; continue; }
    for palabra in HOME 'XDG_*' secretos publiques gastes bloqueado; do
      case "$ej" in *"$palabra"*) ;; *) echo "build.js $l: Límites de ejecutor sin «$palabra»"; malo=1 ;; esac
    done
  done
  [ "$malo" = 0 ]
}

chk_evaluador() { # skill-dir
  local sk="$1" sec f l malo=0 frase n
  local f1='partes de que no funciona hasta verla funcionar' f2='úsalo como lo usaría una persona' f3='No toques el código ni los tests'
  capturas "$sk" || return 1
  sec="$(awk '/^## Evaluador/ {on=1; next} on && /^## / {exit} on {print}' "$sk/agentes.md" | colapsa)"
  for frase in "$f1" "$f2" "$f3"; do
    case "$sec" in *"$frase"*) ;; *) echo "agentes.md § Evaluador: falta «$frase»"; malo=1 ;; esac
  done
  n="$(jq '[.prompts[] | select(.label | startswith("evaluador:"))] | length' "$W/build.json")"
  [ "$n" -ge 3 ] || { echo "build.js: esperaba 3 prompts evaluador:*, hay $n"; return 1; }
  # Las tres frases solo van juntas en la evaluación fresca; los replays llevan las dos de `comun`.
  for l in $(sin_texto "$W/build.json" '^evaluador:1$' "$f2"); do echo "build.js $l: falta «$f2»"; malo=1; done
  for frase in "$f1" "$f3"; do
    for l in $(sin_texto "$W/build.json" '^evaluador:' "$frase"); do echo "build.js $l: falta «$frase»"; malo=1; done
  done
  [ "$malo" = 0 ]
}

# --- e: el hook no da doctrina de ejecutor a workflow-subagent, y sí a un tipo desconocido
chk_hook() { # perfiles
  local perfiles="$1" w tipo ctx rc malo=0
  w="$(nuevo_dir)"
  for tipo in workflow-subagent tipo-inventado; do
    ctx="$(printf '{"agent_type":"%s","session_id":"s","agent_id":"a","cwd":"%s"}' "$tipo" "$w" \
      | REFLEX_INJECT_PROFILES="$perfiles" REFLEX_LOG_FILE="$w/log" "$SCRIPT_DIR/subagent-inject.sh" 2>"$w/err" | jq -r '.hookSpecificOutput.additionalContext // empty')"
    rc=$?
    [ "$rc" = 0 ] || { echo "subagent-inject.sh con $tipo: exit $rc"; malo=1; }
    case "$ctx" in *'=== Contexto inyectado'*) ;; *) echo "subagent-inject.sh con $tipo: no inyectó contexto"; malo=1 ;; esac
    case "$tipo:$ctx" in
      workflow-subagent:*'Eres un ejecutor'*) echo "workflow-subagent recibe «Eres un ejecutor»"; malo=1 ;;
      tipo-inventado:*'Eres un ejecutor'*) ;;
      tipo-inventado:*) echo "tipo inventado no recibe «Eres un ejecutor»: la comprobación no distingue"; malo=1 ;;
    esac
  done
  [ "$malo" = 0 ]
}

# --- f: el documento y sus referencias
chk_documento() { # skill-dir
  local sk="$1" skills t h f malo=0 doc
  skills="$(dirname "$sk")"
  for doc in SKILL.md campana.md agentes.md; do
    [ -f "$sk/$doc" ] || { echo "falta $sk/$doc"; malo=1; continue; }
    # shellcheck disable=SC2016 # los backticks son literales del markdown buscado
    for t in $(grep -ohE '`(agentes\.md|campana\.md|workflows/(plan|build)\.js)`' "$sk/$doc" | tr -d '`' | sort -u); do
      [ -f "$sk/$t" ] || { echo "$doc cita $t y no existe"; malo=1; }
    done
  done
  for t in 'agentes.md' 'campana.md' 'workflows/plan.js' 'workflows/build.js'; do
    grep -qF "\`$t\`" "$sk/SKILL.md" "$sk/campana.md" "$sk/agentes.md" || { echo "ningún documento cita $t"; malo=1; }
  done
  for h in '## Elige recorrido' '## Carril pequeño' '## Carril grande sin Workflow' '## Campaña con Workflow' '## Pide aprobación antes de' '## Cierre'; do
    grep -qxF "$h" "$sk/SKILL.md" || { echo "SKILL.md perdió el encabezado «$h»"; malo=1; }
  done
  for f in plan orchestrate; do
    grep -qF '../factory/agentes.md' "$skills/$f/SKILL.md" 2>/dev/null || { echo "$f/SKILL.md no cita ../factory/agentes.md"; malo=1; }
    [ -f "$skills/$f/../factory/agentes.md" ] || { echo "$f/SKILL.md: ../factory/agentes.md no existe"; malo=1; }
  done
  [ "$malo" = 0 ]
}

# Barrido del nombre viejo. Los patrones van partidos para que este fichero no se contenga a sí mismo.
chk_barrido() {
  local pat out malo=0 f
  pat='exo:''libre|skills/''libre|\.\./''libre'
  out="$(cd "$REPO" && grep -rnIE "$pat" plugins README.md docs/arquitectura.md engine/kb-template evals/li''bre-reviewer .github --exclude-dir=corridas 2>/dev/null)"
  [ -z "$out" ] || { printf '%s\n' "$out"; malo=1; }
  local nombre='li''bre'
  for f in README.md plugins/exo/README.md docs/arquitectura.md docs/upstream/ledger.md plugins/exo/.claude-plugin/plugin.json plugins/exo/.codex-plugin/plugin.json .claude-plugin/marketplace.json; do
    out="$(cd "$REPO" && grep -nF -e "· $nombre ·" -e "| $nombre |" "$f" 2>/dev/null; grep -nE "^$nombre, " "$f" 2>/dev/null)"
    [ -z "$out" ] || { printf '%s\n' "$out" | sed "s|^|$f:|"; malo=1; }
  done
  for f in README.md plugins/exo/README.md docs/arquitectura.md; do
    out="$(cd "$REPO" && grep -nF "\`$nombre\`" "$f" 2>/dev/null)"
    [ -z "$out" ] || { printf '%s\n' "$out" | sed "s|^|$f:|"; malo=1; }
  done
  [ "$malo" = 0 ]
}

# --- g: los comandos de git de campana.md sobre la principal y el plan, corridos en repos de juguete.
# Una receta mala aquí pierde el commit del plan sin dar error.
bloque_con() { # campana.md texto → el bloque de código que lo contiene, con los marcadores resueltos
  awk -v t="$2" '/^ *```/ {if (dentro && index(b, t)) {printf "%s", b; exit} dentro = !dentro; b = ""; next} dentro {b = b $0 "\n"}' "$1" \
    | sed 's/<principal>/principal/g; s/<rama>/version/g; s/plan-vN/plan-v1/g'
}

chk_mezcla() { # skill-dir
  local sk="$1" tiene sacar forma r malo=0 plan
  tiene="$(bloque_con "$sk/campana.md" '--no-merges --oneline HEAD')"
  sacar="$(bloque_con "$sk/campana.md" 'PUNTA=archivo/')"
  if [ -z "$tiene" ] || [ -z "$sacar" ]; then echo "campana.md perdió el comando que mira si hay plan o la receta que saca la mezcla"; return 1; fi
  local -x GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@exo.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@exo.invalid
  for forma in en_la_rama por_una_tarea; do
    r="$(nuevo_dir)"
    git -C "$r" init -q -b principal; mkdir "$r/.fabrica"
    # La principal ya trae un plan con el mismo nombre, de otra campaña.
    echo viejo >"$r/.fabrica/plan-v1.json"; echo a >"$r/congelado"; git -C "$r" add -A; git -C "$r" commit -qm base
    git -C "$r" update-ref refs/remotes/origin/principal principal
    git -C "$r" checkout -q -b version
    [ -z "$(cd "$r" && bash -c "$tiene")" ] || { echo "$forma: dice que hay plan en una rama nueva"; malo=1; }
    # Sin plan propio, una mezcla que trae el de otra campaña tampoco cuenta.
    git -C "$r" checkout -q -b ajena; echo ajeno >"$r/.fabrica/plan-v1.json"; git -C "$r" commit -qam ajeno
    git -C "$r" checkout -q -b sinplan version; echo y >"$r/otro"; git -C "$r" add otro; git -C "$r" commit -qm otro
    git -C "$r" update-ref refs/remotes/origin/principal ajena; git -C "$r" merge -q --no-edit ajena
    [ -z "$(cd "$r" && bash -c "$tiene")" ] || { echo "$forma: toma por propio el plan que trajo una mezcla"; malo=1; }
    git -C "$r" update-ref refs/remotes/origin/principal principal; git -C "$r" checkout -q version
    echo nuevo >"$r/.fabrica/plan-v1.json"; git -C "$r" commit -qam plan; plan="$(git -C "$r" rev-parse HEAD)"
    git -C "$r" checkout -q principal; echo b >"$r/congelado"; git -C "$r" commit -qam "cambia la principal"
    git -C "$r" update-ref refs/remotes/origin/principal principal
    if [ "$forma" = en_la_rama ]; then
      git -C "$r" checkout -q version
    else
      git -C "$r" checkout -q -b tarea # nace de la principal y mezcla la versión encima
    fi
    git -C "$r" merge -q --no-edit "$([ "$forma" = en_la_rama ] && echo principal || echo version)"
    echo x >"$r/producto"; git -C "$r" add -A; git -C "$r" commit -qm trabajo
    [ "$forma" = en_la_rama ] || { git -C "$r" checkout -q version; git -C "$r" merge -q --no-edit tarea; }
    [ -n "$(cd "$r/.fabrica" && bash -c "$tiene")" ] || { echo "$forma: no ve el plan tras la mezcla"; malo=1; }
    (cd "$r" && bash -ec "$sacar") >"$r.log" 2>&1
    grep -qx "base: $plan" "$r.log" || { echo "$forma: la receta falla: $(tail -1 "$r.log")"; malo=1; }
    if [ "$(git -C "$r" diff --name-only "$plan" HEAD)" != producto ] || ! git -C "$r" merge-base --is-ancestor "$plan" HEAD; then
      echo "$forma: tras sacar la mezcla no quedan el plan y el trabajo, y nada más: $(git -C "$r" log --format=%s | tr '\n' ',')"; malo=1
    fi
    # La segunda vez no puede partir del archivo de la primera: perdería lo hecho entre medias.
    echo z >"$r/segundo"; git -C "$r" add segundo; git -C "$r" commit -qm segundo; git -C "$r" merge -q --no-edit principal
    (cd "$r" && bash -c "$sacar") >"$r.log" 2>&1
    [ "$(git -C "$r" diff --name-only "$plan" HEAD | tr '\n' ' ')" = 'producto segundo ' ] || { echo "$forma: la receta por segunda vez pierde trabajo o deja la mezcla"; malo=1; }
  done
  [ "$malo" = 0 ]
}

correr() { # nombre función args...
  local nombre="$1" out; shift
  if out="$("$@")"; then ok "$nombre"; else fail "$nombre"; printf '%s\n' "$out" | sed 's/^/    /'; fi
}

correr contrato_plan_build_con_el_jq_de_campana chk_cadena "$SKILL"
correr contrato_limites_identicos chk_limites "$SKILL"
correr contrato_evaluador_en_dos_sitios chk_evaluador "$SKILL"
correr contrato_hook_sin_doctrina_de_ejecutor chk_hook "$PROFILES"
correr contrato_documento_sin_referencias_rotas chk_documento "$SKILL"
correr contrato_sin_nombre_viejo chk_barrido
correr contrato_sacar_la_mezcla_conserva_plan_y_trabajo chk_mezcla "$SKILL"

# --- h: mutantes. Cada uno sobre una copia; su comprobación tiene que caer, con el motivo esperado.
mutante() { # nombre función arg esperado-en-la-salida
  local nombre="$1" fn="$2" arg="$3" espera="$4" out
  if out="$("$fn" "$arg")"; then
    fail "mutante $nombre sobrevive: la comprobación sigue en verde"
  else
    case "$out" in
      *"$espera"*) ok "mutante $nombre cazado" ;;
      *) fail "mutante $nombre cae por otra causa — esperaba «$espera», obtuve: $(printf '%s' "$out" | head -3)" ;;
    esac
  fi
}
copia_skill() { local d; d="$(nuevo_dir)/factory"; cp -r "$SKILL" "$d"; printf '%s' "$d"; }

M="$(copia_skill)"
# La última interpolación de LIMITES de plan.js es la del prompt del deductivo.
n="$(grep -n '^[$]{LIMITES}`' "$M/workflows/plan.js" | tail -1 | cut -d: -f1)"
[ -n "$n" ] && sed -i "${n}s/\${LIMITES}//" "$M/workflows/plan.js"
mutante sin_limites_en_plan chk_limites "$M" 'plan.js deductivo'

M="$(copia_skill)"
sed -i 's/trabajas en solo lectura/trabajas en lectura/' "$M/agentes.md"
mutante palabra_de_limites_cambiada_en_agentes chk_limites "$M" 'no lleva el bloque Límites'

M="$(copia_skill)"
sed -i 's/úsalo como lo usaría una persona/úsalo/' "$M/workflows/build.js"
mutante sin_frase_ancla_del_evaluador chk_evaluador "$M" 'build.js evaluador:1'

MP="$(nuevo_dir)/perfiles.json"
sed 's/"workflow-subagent": "reducido"/"workflow-subagent": "doctrina"/' "$PROFILES" >"$MP"
mutante workflow_subagent_con_doctrina chk_hook "$MP" 'workflow-subagent recibe'

M="$(copia_skill)"
sed -i "/jq '(\.result \/\/ \.)/d" "$M/campana.md"
mutante sin_linea_jq_en_campana chk_cadena "$M" 'perdió el comando jq'

M="$(copia_skill)"
# shellcheck disable=SC2016 # el $PLAN y el $( son literales de la receta
sed -i 's/ && git reset --keep "\$PLAN" &&$//; s/^     git cherry-pick \$(.*/   M=$(git rev-list --merges -1 HEAD); git rebase --onto $M^ $M/' "$M/campana.md"
mutante receta_con_rebase_onto chk_mezcla "$M" 'por_una_tarea: tras sacar la mezcla'

M="$(copia_skill)"
sed -i 's/^   PUNTA=.*/   PUNTA=archivo\/<rama>/; s/branch -f/branch/; s/ && git reset --keep/; git reset --keep/' "$M/campana.md"
mutante receta_con_archivo_fijo chk_mezcla "$M" 'por segunda vez'

printf '\n%d pass, %d fail\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
