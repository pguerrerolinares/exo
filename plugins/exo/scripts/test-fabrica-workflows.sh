#!/usr/bin/env bash
# Test de los Workflows de exo:fabrica (plan.js, build.js) en el sandbox: sin agentes, captura cada prompt.
# Sin node: SKIP (exit 0); EXO_REQUIRE_NODE=1 lo convierte en fallo.
# FABRICA_WORKFLOWS_DIR apunta el test a otra copia de los .js.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$SCRIPT_DIR/../../.." && pwd)"
WF="${FABRICA_WORKFLOWS_DIR:-$REPO/plugins/exo/skills/fabrica/workflows}"
DATA="$SCRIPT_DIR/testdata/fabrica"
SANDBOX="$DATA/sandbox.mjs"

if ! command -v node >/dev/null 2>&1; then
  echo "SKIP: node no está en PATH"
  [ "${EXO_REQUIRE_NODE:-}" = 1 ] && exit 1
  exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0
ok()   { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s\n' "$1"; FAIL=$((FAIL+1)); }
check() { # nombre esperado obtenido
  if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 — esperaba «$2», obtuve «$3»"; fi
}

# sandbox <dir-wf> <script> <salida> [args del sandbox...]; devuelve el exit del sandbox.
sandbox() {
  local dir="$1" script="$2" out="$3"; shift 3
  node "$SANDBOX" "$dir/$script" "$@" >"$out" 2>"$out.err"
}

# Valor de una constante `const NOMBRE = ...` de una sola línea, con espacios colapsados.
constante() { # fichero nombre
  node -e '
    const fs = require("node:fs"), vm = require("node:vm")
    const [f, n] = process.argv.slice(1)
    const l = fs.readFileSync(f, "utf8").split("\n").find(x => x.startsWith("const " + n + " = "))
    if (!l) process.exit(3)
    process.stdout.write(vm.runInNewContext(l.replace(/^const /, "var ") + ";" + n).replace(/\s+/g, " ").trim())
  ' "$1" "$2"
}

# Labels cuyo prompt (espacios colapsados) no contiene $2; solo los que casan con el regex $3 (o no casan si $4=no).
sin_texto() { # salida texto regex-labels [no]
  jq -r --arg t "$2" --arg re "$3" --arg neg "${4:-}" '
    .prompts[]
    | select(((.label | test($re)) and $neg == "") or ((.label | test($re) | not) and $neg == "no"))
    | select((.prompt | gsub("\\s+"; " ")) | contains($t) | not)
    | .label' "$1"
}

EJEC='^(tarea|integrar|arreglo|rediseño):'

# Falla (devuelve 1) imprimiendo los labels que no llevan su bloque de Límites.
limites_ok() { # dir-wf script salida args...
  local dir="$1" script="$2" out="$3"; shift 3
  sandbox "$dir" "$script" "$out" "$@" || return 1
  local lim ej malos
  lim="$(constante "$dir/$script" LIMITES)" || { echo "sin constante LIMITES"; return 1; }
  malos="$(sin_texto "$out" "$lim" "$EJEC" no)"
  if constante "$dir/$script" LIMITES_EJECUTOR >"$TMP/ej.txt" 2>/dev/null; then
    ej="$(cat "$TMP/ej.txt")"
    malos="$malos$(sin_texto "$out" "$ej" "$EJEC")"
  elif [ "$(jq -r --arg re "$EJEC" '[.prompts[] | select(.label | test($re))] | length' "$out")" != 0 ]; then
    malos="$malos(sin LIMITES_EJECUTOR)"
  fi
  [ -z "$malos" ] || { echo "$malos"; return 1; }
}

ARGS_BUILD="$(cat "$DATA/args-build.json")"
ARGS_PLAN="$(cat "$DATA/args-plan.json")"

for f in plan.js build.js; do
  { echo '(async () => {'; sed 's/^export const meta/const meta/' "$WF/$f"; echo '})()'; } >"$TMP/chk-$f"
  if node --check "$TMP/chk-$f" 2>"$TMP/chk.err"; then ok "sintaxis $f"; else fail "sintaxis $f: $(head -2 "$TMP/chk.err")"; fi
done

# --- plan.js
sandbox "$WF" plan.js "$TMP/plan-obj.json" --args "$ARGS_PLAN"; rc=$?
check plan_args_objeto_exit0 0 "$rc"
check plan_devuelve_plan_escenarios_build true "$(jq '.ok and (.result | has("plan") and has("escenarios") and (.build // .result.build | has("tareas") and has("ids")))' "$TMP/plan-obj.json")"
n="$(jq '.prompts | length' "$TMP/plan-obj.json")"
if [ "$n" -ge 5 ]; then ok "plan_emite_5_prompts_o_mas ($n)"; else fail "plan_emite_5_prompts_o_mas ($n)"; fi
sandbox "$WF" plan.js "$TMP/plan-str.json" --args "$ARGS_PLAN" --args-string; rc=$?
check plan_args_string_exit0 0 "$rc"
check plan_args_string_devuelve_build true "$(jq '.ok and (.result.build | has("tareas") and has("ids"))' "$TMP/plan-str.json")"

# --- build.js
sandbox "$WF" build.js "$TMP/verde.json" --args "$ARGS_BUILD" --guion "$DATA/build-verde.json"; rc=$?
check build_verde_exit0 0 "$rc"
check build_verde_mergeable true "$(jq '.result.mergeable' "$TMP/verde.json")"
check build_verde_pasan_todos true "$(jq '.result.pasan == .result.total and .result.total == 3' "$TMP/verde.json")"
sandbox "$WF" build.js "$TMP/reincide.json" --args "$ARGS_BUILD" --guion "$DATA/build-reincide.json"; rc=$?
check build_reincide_exit0 0 "$rc"

# Presencia antes que contenido: una clase de prompt ausente haría vacua la comprobación de Límites.
faltan=""
labels="$(jq -r '.prompts[].label' "$TMP/reincide.json")"
for esperado in tarea:T1 tarea:T2 tarea:T3 integrar:ola-1 evaluador:1 arreglo:1 evaluador:2 rediseño:2 evaluador:3; do
  printf '%s\n' "$labels" | grep -qxF "$esperado" || faltan="$faltan $esperado"
done
check build_reincide_emite_todos_los_labels "" "$faltan"
if jq -r '.prompts[].label' "$TMP/verde.json" | grep -qxF integrar:ola-1; then ok build_verde_emite_integrar; else fail build_verde_emite_integrar; fi

# --- Límites en cada prompt
malos="$(limites_ok "$WF" plan.js "$TMP/lim-plan.json" --args "$ARGS_PLAN")"
check limites_plan_en_todos_los_prompts "" "$malos"
malos="$(limites_ok "$WF" build.js "$TMP/lim-build.json" --args "$ARGS_BUILD" --guion "$DATA/build-reincide.json")"
check limites_build_en_todos_los_prompts "" "$malos"

# --- Despersonalización
hits="$(grep -lE 'Paul|--db' "$WF/plan.js" "$WF/build.js" 2>/dev/null)"
check fuente_sin_Paul_ni_db "" "$hits"
hits="$(jq -r '.prompts[] | select(.prompt | test("Paul|--db")) | .label' "$TMP/plan-obj.json" "$TMP/reincide.json")"
check prompts_sin_Paul_ni_db "" "$hits"

# --- Validación de args
sandbox "$WF" plan.js "$TMP/e1.json" --args '{}'; rc=$?
check plan_sin_idea_exit1 1 "$rc"
check plan_sin_idea_error "true" "$(jq '.ok == false and (.error | contains("args.idea"))' "$TMP/e1.json")"
sandbox "$WF" build.js "$TMP/e2.json" --args '{}'; rc=$?
check build_sin_plan_exit1 1 "$rc"
check build_sin_plan_error "true" "$(jq '.error | contains("args.plan")' "$TMP/e2.json")"
SIN_RAMA="$(jq -c 'del(.rama)' "$DATA/args-build.json")"
sandbox "$WF" build.js "$TMP/e3.json" --args "$SIN_RAMA"; rc=$?
check build_sin_rama_exit1 1 "$rc"
check build_sin_rama_error "true" "$(jq '.error | contains("args.rama")' "$TMP/e3.json")"
sandbox "$WF" plan.js "$TMP/e4.json" --args hola --args-string; rc=$?
check plan_args_string_hola_exit1 1 "$rc"
check plan_args_string_hola_error "true" "$(jq '.ok == false and (.error | contains("args.idea"))' "$TMP/e4.json")"
node "$SANDBOX" "$WF/plan.js" --args 'no-json' >/dev/null 2>&1; rc=$?
check sandbox_args_no_json_exit2 2 "$rc"

# --- Falsabilidad: copias rotas a propósito tienen que hacer caer su comprobación
COPIA="$TMP/copia"
mkdir -p "$COPIA"
cp "$WF/plan.js" "$WF/build.js" "$COPIA/"
# Borra la interpolación de LIMITES del prompt del deductivo (la última del fichero).
n_lim="$(grep -n '^[$]{LIMITES}`' "$COPIA/plan.js" | tail -1 | cut -d: -f1)"
sed -i "${n_lim}s/\${LIMITES}//" "$COPIA/plan.js"
malos="$(limites_ok "$COPIA" plan.js "$TMP/mut1.json" --args "$ARGS_PLAN")"
case "$malos" in *deductivo*) ok "mutacion_sin_limites_cae_nombrando_deductivo" ;; *) fail "mutacion_sin_limites_cae_nombrando_deductivo — obtuve «$malos»" ;; esac

cp "$WF/plan.js" "$COPIA/plan.js"
sed -i 's/^let a = args || {}$/Date.now()\n&/' "$COPIA/plan.js"
sandbox "$COPIA" plan.js "$TMP/mut2.json" --args "$ARGS_PLAN"; rc=$?
check mutacion_date_now_exit1 1 "$rc"
check mutacion_date_now_nombra_api true "$(jq '.error | contains("Date.now")' "$TMP/mut2.json")"

printf '\n%d pass, %d fail\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
