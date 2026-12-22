#!/usr/bin/env bash
# Test de los Workflows de exo:factory (plan.js, build.js) en el sandbox: sin agentes, captura cada prompt.
# Sin node: SKIP (exit 0); EXO_REQUIRE_NODE=1 lo convierte en fallo.
# FABRICA_WORKFLOWS_DIR apunta el test a otra copia de los .js.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$SCRIPT_DIR/../../.." && pwd)"
WF="${FABRICA_WORKFLOWS_DIR:-$REPO/plugins/exo/skills/factory/workflows}"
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

EJEC='^(tarea|integrar|arreglo|rediseño|checks):'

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
check plan_trae_simple true "$(jq '.result.plan.simple | type == "string" and length > 0' "$TMP/plan-obj.json")"

GUION_PLAN_CV='{"planner":{"objetivo_version":"o","apuesta":"a","receta":"r","tareas":[{"id":"T1","titulo":"t","brief":"b","ficheros":["f"],"hecho":"h","ola":1}],"escenarios":[{"id":"e1","historia":"h","pasos":["p"],"se_cumple_si":"s"}],"congelados":[".fabrica/arreglos.md","fix.json"],"verificacion":["make test"]},"deductivo":{"mas_debil":"m","prueba":"p","resultado_prueba":"r","cambios":[]}}'
printf '%s' "$GUION_PLAN_CV" >"$TMP/guion-plan-cv.json"
sandbox "$WF" plan.js "$TMP/plan-cv.json" --args "$(jq -c '. + {skill: "sello"}' <<<"$ARGS_PLAN")" --guion "$TMP/guion-plan-cv.json"
check plan_build_lleva_congelados_sin_bitacora_y_verificacion '[["fix.json"],["make test"],"sello"]' "$(jq -c '.result | [.build.congelados, .build.verificacion, .skill]' "$TMP/plan-cv.json")"

GUION_PLAN_MS="$(jq -c '.deductivo += {mas_simple: {version: "v", pasa_aceptacion_porque: "p", evidencia: "e"}}' <<<"$GUION_PLAN_CV")"
printf '%s' "$GUION_PLAN_MS" >"$TMP/guion-plan-ms.json"
sandbox "$WF" plan.js "$TMP/plan-ms.json" --args "$ARGS_PLAN" --guion "$TMP/guion-plan-ms.json"
check contraste_lleva_mas_simple '["v",0]' "$(jq -c '.result.contraste | [.mas_simple.version, (.aplicados | length)]' "$TMP/plan-ms.json")"

# `adoptar` sin coste no llega al planner como veredicto; con coste, llega con él. El resto no lo necesita.
jq -nc '{"scout:fuera": {hallazgos: [
  {nombre: "con", veredicto: "adoptar", coste: "3 deps, 2 MB, un 10 %, reversible sí"},
  {nombre: "sin", veredicto: "adoptar"}, {nombre: "vacio", veredicto: "adoptar", coste: " "},
  {nombre: "sindato", veredicto: "adoptar", coste: "Sin  dato: no lo miré"}, {nombre: "na", veredicto: "adoptar", coste: "N/A"}, {nombre: "parcial", veredicto: "adoptar", coste: "sin dato de tamaño; 3 deps"}, {nombre: "otro", veredicto: "inspirarse"}]},
  "scout:repo": {hallazgos: []}}' >"$TMP/guion-coste.json"
sandbox "$WF" plan.js "$TMP/coste.json" --args "$ARGS_PLAN" --guion "$TMP/guion-coste.json"
check planner_recibe_adoptar_solo_con_coste '[["con","adoptar","3 deps, 2 MB, un 10 %, reversible sí"],["sin",false],["vacio",false],["sindato",false],["na",false],["parcial","adoptar","sin dato de tamaño; 3 deps"],["otro","inspirarse",null]]' \
  "$(jq -c '.prompts[] | select(.label == "planner") | .prompt | capture("Prior art:\n(?<j>\\[.*?\n\\])"; "m").j | fromjson
    | map(if (.nombre | IN("sin", "vacio", "sindato", "na")) then [.nombre, .veredicto == "adoptar"] else [.nombre, .veredicto, .coste] end)' "$TMP/coste.json")"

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

# --- Cortes y relanzamientos del bucle
# bucle <nombre> <args-json> <guion-json>: corre build.js y deja la salida en $TMP/<nombre>.json.
bucle() {
  printf '%s' "$3" >"$TMP/$1.guion"
  sandbox "$WF" build.js "$TMP/$1.json" --args "$2" --guion "$TMP/$1.guion"
}
res() { jq -c ".result | $2" "$TMP/$1.json"; }
etiquetas() { jq -r '[.prompts[].label] | join(" ")' "$TMP/$1.json"; }
SOLO_BUCLE="$(jq -c 'del(.tareas)' "$DATA/args-build.json")"
EV_VERDE="$(jq -c '.["evaluador:1"]' "$DATA/build-verde.json")"
PERDIDA='{"clave":"pierde-borrador","que":"se borra","gravedad":"perdida_datos","reproduccion":"quitar la KB"}'

# Sin evaluación no hay puntuación: ni 3/3 ni 0/3.
bucle mudo "$ARGS_BUILD" "$(jq -c '. + {"evaluador:1": null}' "$DATA/build-verde.json")"
check sin_evaluacion_pasan_null '[false,null,3]' "$(res mudo '[.mergeable, .pasan, .total]')"

# Un hallazgo que bloquea sobrevive al corte y al relanzamiento hasta que alguien lo cierre.
bucle corte "$SOLO_BUCLE" "$(jq -nc --argjson e "$EV_VERDE" --argjson h "$PERDIDA" '{"evaluador:1": ($e | .hallazgos = [$h]), "arreglo:1": null}')"
check continuar_lleva_hallazgos_abiertos '["pierde-borrador"]' "$(res corte '[.continuar.hallazgos[]?.clave]')"
CONT="$(jq -c --argjson c "$(res corte .continuar)" '. + {continuar: $c}' <<<"$SOLO_BUCLE")"
CALLA="$(jq -nc --argjson e "$EV_VERDE" '{"evaluador:1": ($e | .commit = "c2")}')"
bucle calla "$CONT" "$(jq -c '. + {"rediseño:1": null, "arreglo:1": null}' <<<"$CALLA")"
check relanzado_sin_mencionar_el_hallazgo_no_es_mergeable '[false,["pierde-borrador"]]' "$(res calla '[.mergeable, .bloqueantes]')"
check relanzado_el_evaluador_recibe_el_hallazgo true "$(jq '.prompts[0].prompt | contains("pierde-borrador") and contains("quitar la KB")' "$TMP/calla.json")"
bucle cierra "$CONT" "$(jq -c '.["evaluador:1"].cerrados = ["pierde-borrador"]' <<<"$CALLA")"
check relanzado_y_cerrado_es_mergeable '[true,[]]' "$(res cierra '[.mergeable, .bloqueantes]')"
bucle fresco "$(jq -c '.replay = false' <<<"$CONT")" "$CALLA"
check relanzado_fresco_recibe_el_hallazgo true "$(jq '.prompts[0].prompt | contains("pierde-borrador")' "$TMP/fresco.json")"
# Si el evaluador del relanzamiento muere, la memoria recibida se devuelve entera.
bucle muere "$CONT" '{"evaluador:1": null}'
check relanzado_que_muere_conserva_continuar "$(res corte .continuar)" "$(res muere .continuar)"
# Un fichero congelado modificado también sobrevive al corte.
bucle hielo "$SOLO_BUCLE" "$(jq -nc --argjson e "$EV_VERDE" '{"evaluador:1": ($e | .congelados_tocados = ["fix.json"]), "arreglo:1": null}')"
check continuar_lleva_congelados '["fix.json"]' "$(res hielo '.continuar.congelados')"

# Una tarea bloqueada para la construcción: se integra lo hecho y no se construye ni se evalúa encima.
bucle bloq "$ARGS_BUILD" "$(jq -c '.["tarea:T2"] = {estado: "bloqueado", resumen: "falta X"}' "$DATA/build-verde.json")"
check bloqueo_no_sigue 'tarea:T1 tarea:T2 integrar:ola-1' "$(etiquetas bloq)"
check bloqueo_devuelve_pendientes '[false,null,["T2","T3"],false]' "$(res bloq '[.mergeable, .pasan, .pendientes, .reanudable]')"
check bloqueo_lo_nombra true "$(res bloq '.corte | contains("T2") and contains("falta X")')"
# Un agente muerto (cuota, facturación) para en seco: ni integra ni lanza más, y se reanuda.
bucle cuota "$ARGS_BUILD" "$(jq -c '.["tarea:T2"] = null' "$DATA/build-verde.json")"
check agente_muerto_no_sigue 'tarea:T1 tarea:T2' "$(etiquetas cuota)"
check agente_muerto_es_reanudable '[["T2","T3"],true]' "$(res cuota '[.pendientes, .reanudable]')"
check agente_muerto_no_pierde_lo_hecho '["T1: rama wt-T1 (a1)"]' "$(res cuota .sin_integrar)"
check agente_muerto_no_es_bloqueo '["hecho","sin_resultado"]' "$(res cuota '[.tareas[].estado]')"
bucle integ "$ARGS_BUILD" "$(jq -c '.["integrar:ola-1"] = null' "$DATA/build-verde.json")"
check integrador_muerto_no_pierde_lo_hecho '[["T3"],2]' "$(res integ '[.pendientes, (.sin_integrar | length)]')"
check integrador_muerto_no_sigue 'tarea:T1 tarea:T2 integrar:ola-1 true' "$(etiquetas integ) $(res integ .reanudable)"
bucle suelta "$ARGS_BUILD" "$(jq -c '.["integrar:ola-1"] = {integradas: ["wt-T1"], sin_integrar: ["wt-T2"], verde: true}' "$DATA/build-verde.json")"
check rama_sin_integrar_no_sigue 'tarea:T1 tarea:T2 integrar:ola-1 ["wt-T2"]' "$(etiquetas suelta) $(res suelta .sin_integrar)"
# Trabajo que se cae sin avisar: la tarea no dice su rama, o el integrador omite una.
bucle sinrama "$ARGS_BUILD" "$(jq -c 'del(.["tarea:T2"].rama)' "$DATA/build-verde.json")"
check hecha_sin_rama_corta '[false,1,true]' "$(res sinrama '[.mergeable, (.sin_integrar | length), (.corte | contains("T2"))]')"
bucle omite "$ARGS_BUILD" "$(jq -c '.["integrar:ola-1"] = {integradas: ["T1 (wt-T1, fast-forward)", "T20"], verde: true}' "$DATA/build-verde.json")"
check integrador_que_omite_una_rama_corta '[false,["T2: rama wt-T2 (b1)"]]' "$(res omite '[.mergeable, .sin_integrar]')"
# El congelado tocado no se olvida si el evaluador muere justo después del arreglo.
bucle hielo2 "$SOLO_BUCLE" "$(jq -nc --argjson e "$EV_VERDE" '{"evaluador:1": ($e | .congelados_tocados = ["fix.json"]), "arreglo:1": {estado: "hecho", resumen: "r"}, "evaluador:2": null}')"
check congelados_sobreviven_al_evaluador_muerto '["fix.json"]' "$(res hielo2 .continuar.congelados)"
check verde_sin_pendientes '[[],false,""]' "$(jq -c '.result | [.pendientes, .reanudable, .corte]' "$TMP/verde.json")"

# «roto» bloquea: dispara arreglo y, sin cerrarse, no es mergeable.
ROTO='{"clave":"purga-negativa","que":"borra de más","gravedad":"roto","reproduccion":"purgar --dias -5"}'
bucle roto "$SOLO_BUCLE" "$(jq -nc --argjson e "$EV_VERDE" --argjson h "$ROTO" '{"evaluador:1": ($e | .hallazgos = [$h]), "arreglo:1": null}')"
check roto_bloquea_y_pide_arreglo '[false,["purga-negativa"],true]' "$(res roto '[.mergeable, .bloqueantes, (.corte | contains("arreglador"))]')"
check gravedades_definidas_en_el_prompt true "$(jq '.prompts[0].prompt | contains("roto, una función prometida no hace lo que dice") and contains("Todas menos molesto impiden mergear")' "$TMP/roto.json")"

# Un árbol sucio es pendiente: el arreglador recibe la orden de commitear lo generado.
bucle sucio "$SOLO_BUCLE" "$(jq -nc --argjson e "$EV_VERDE" '{"evaluador:1": ($e | .limpio = false), "arreglo:1": {estado: "hecho", resumen: "r"}, "evaluador:2": ($e | .commit = "c2")}')"
check sucio_lanza_arreglo_y_cierra_limpio '["evaluador:1 arreglo:1 evaluador:2",true]' "$(jq -c '[([.prompts[].label] | join(" ")), .result.mergeable]' "$TMP/sucio.json")"
check sucio_el_arreglo_pide_commitear true "$(jq '.prompts[] | select(.label == "arreglo:1") | .prompt | contains("cambios sin commitear") and contains("git status --short vacío")' "$TMP/sucio.json")"

# Congelados: llegan a quien construye, arregla y evalúa desde el principio; la bitácora nunca es congelado.
CONG="$(jq -c '. + {congelados: ["fix.json", ".fabrica/arreglos.md"], base: "b0"}' "$DATA/args-build.json")"
bucle cong "$CONG" "$(cat "$DATA/build-verde.json")"
check congelados_en_tarea_y_evaluador '[true,true,true]' "$(jq -c '[(.prompts[] | select(.label == "tarea:T1") | .prompt | contains("congelados del plan, que nadie modifica para que algo pase: fix.json.") and contains("git diff --cached --stat -- fix.json")),
  (.prompts[] | select(.label == "evaluador:1") | .prompt | contains("Congelados del plan: fix.json.") and contains("git diff --stat b0 HEAD -- fix.json .fabrica/arreglos.md")),
  (.prompts[] | select(.label == "tarea:T1") | .prompt | contains(".fabrica/arreglos.md solo crece"))]' "$TMP/cong.json")"
check bitacora_no_es_congelado false "$(jq '.prompts[] | select(.label == "tarea:T1") | .prompt | test("modifica para que algo pase: [^\\n]*arreglos\\.md\\. Antes")' "$TMP/cong.json")"
check tarea_termina_limpia true "$(jq '.prompts[] | select(.label == "tarea:T1") | .prompt | contains("git status --short vacío")' "$TMP/cong.json")"

# Un congelado que sigue tocado tras pedir que se devuelva corta: otra ronda solo lo revertiría.
HIELO_EV="$(jq -c '.congelados_tocados = ["fix.json"]' <<<"$EV_VERDE")"
bucle conflicto "$SOLO_BUCLE" "$(jq -nc --argjson e "$HIELO_EV" '{"evaluador:1": $e, "arreglo:1": {estado: "hecho", resumen: "r"}, "evaluador:2": ($e | .commit = "c2")}')"
check congelado_persistente_corta '["evaluador:1 arreglo:1 evaluador:2",false,true]' "$(jq -c '[([.prompts[].label] | join(" ")), .result.mergeable, (.result.corte | contains("congelados en conflicto con la versión: fix.json"))]' "$TMP/conflicto.json")"
bucle devuelto "$SOLO_BUCLE" "$(jq -nc --argjson e "$HIELO_EV" --argjson v "$EV_VERDE" '{"evaluador:1": $e, "arreglo:1": {estado: "hecho", resumen: "r"}, "evaluador:2": ($v | .commit = "c2")}')"
check congelado_devuelto_es_mergeable '[true,""]' "$(res devuelto '[.mergeable, .corte]')"

# Lo que trajo una mezcla de la principal no se devuelve: revertiría la principal al mergear.
bucle mezcla "$(jq -c '. + {base: "b0"}' <<<"$SOLO_BUCLE")" "$(jq -nc --argjson e "$HIELO_EV" '{"evaluador:1": $e, "arreglo:1": {estado: "bloqueado", resumen: "mezcla de fuera de la versión: m1"}}')"
check arreglador_distingue_la_mezcla_de_la_principal true "$(jq '.prompts[] | select(.label == "arreglo:1") | .prompt | contains("git log --format=%h b0..HEAD -- fix.json") and contains("git branch -a --contains")' "$TMP/mezcla.json")"
check mezcla_de_fuera_corta_nombrandola '[false,true]' "$(res mezcla '[.mergeable, (.corte | contains("mezcla de fuera de la versión: m1"))]')"
# Al relanzar, los congelados se miran contra la base del primer lanzamiento, no contra el HEAD de ahora.
bucle rebase "$(jq -c --argjson c "$(res mezcla '.continuar | del(.desde, .congelados)')" '. + {congelados: ["fix.json"], base: "b9", continuar: $c}' <<<"$SOLO_BUCLE")" "$(jq -nc --argjson e "$EV_VERDE" '{"evaluador:1": $e}')"
check relanzado_conserva_la_base '[true,"b0",true]' "$(jq -c '[(.prompts[0].prompt | contains("git diff --stat b0 HEAD -- fix.json")), .result.continuar.base, .result.mergeable]' "$TMP/rebase.json")"

# Checks del repo al cierre, sobre el commit evaluado.
VER="$(jq -c '. + {verificacion: ["ruff check .", "pytest"], skill: "skill exo 9.9.9 plan.js:aaaa build.js:bbbb"}' "$DATA/args-build.json")"
checks() { # nombre respuesta-checks
  bucle "$1" "$VER" "$(jq -c --argjson c "$2" '. + {"checks:repo": $c}' "$DATA/build-verde.json")"
}
checks chverde '{"commit":"c1","resultados":[{"cmd":"ruff check .","ejecutado":true,"exit":0},{"cmd":"pytest","ejecutado":true,"exit":0}]}'
check checks_verdes_mergeable_y_sello '[true,"skill exo 9.9.9 plan.js:aaaa build.js:bbbb",2]' "$(res chverde '[.mergeable, .skill, (.checks | length)]')"
check checks_prompt_fuerza_ejecucion_real true "$(jq '.prompts[] | select(.label == "checks:repo") | .prompt | contains("ruff check .") and contains("--rerun-tasks") and contains("c1")' "$TMP/chverde.json")"
checks chrojo '{"commit":"c1","resultados":[{"cmd":"ruff check .","ejecutado":true,"exit":1},{"cmd":"pytest","ejecutado":true,"exit":0}]}'
check checks_rojos_bloquean '[false,"checks del repo en rojo: ruff check ."]' "$(res chrojo '[.mergeable, .motivo]')"
checks chbase '{"commit":"c1","resultados":[{"cmd":"ruff check .","ejecutado":true,"exit":1,"rojo_en_base":true},{"cmd":"pytest","ejecutado":true,"exit":0}]}'
check checks_rojos_en_base_informan_sin_bloquear '[true,["ruff check ."]]' "$(res chbase '[.mergeable, .checks_rojos_en_base]')"
checks chnocorre '{"commit":"c1","resultados":[{"cmd":"ruff check .","ejecutado":true,"exit":0}]}'
check checks_sin_ejecutar_bloquean '[false,"checks del repo sin ejecutar: pytest"]' "$(res chnocorre '[.mergeable, .motivo]')"
checks chotro '{"commit":"zz","resultados":[{"cmd":"ruff check .","ejecutado":true,"exit":0},{"cmd":"pytest","ejecutado":true,"exit":0}]}'
check checks_sobre_otro_commit_bloquean false "$(res chotro .mergeable)"
checks chmuerto 'null'
check checks_muertos_bloquean_y_reanudan '[false,true]' "$(res chmuerto '[.mergeable, .reanudable]')"
check sin_verificacion_no_hay_checks false "$(jq '[.prompts[].label] | any(. == "checks:repo")' "$TMP/verde.json")"

# El worktree de una tarea nace de la principal, que puede ir por delante de la versión: mueve su rama a la versión.
# Ni fast-forward (fallaría) ni mezcla (metería la principal en la versión al integrar).
check tarea_aislada_parte_de_la_version 'false false true' "$(jq -r '.prompts[] | select(.label == "tarea:T1") | .prompt | "\(contains("--ff-only")) \(contains("git merge")) \(contains("git reset --keep worktree-fabrica-v1"))"' "$TMP/verde.json")"
check todos_paran_sus_procesos "" "$(sin_texto "$TMP/reincide.json" 'para por su PID los procesos que hayas arrancado' '.')"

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

cp "$WF/plan.js" "$COPIA/plan.js"
# Quita la clave mas_simple de contraste en la copia.
sed -i 's/ \.\.\.(ataque\.mas_simple ? { mas_simple: ataque\.mas_simple } : {}),//' "$COPIA/plan.js"
cmp -s "$WF/plan.js" "$COPIA/plan.js" && fail "mutacion_sin_mas_simple: la copia no cambió"
sandbox "$COPIA" plan.js "$TMP/mut4.json" --args "$ARGS_PLAN" --guion "$TMP/guion-plan-ms.json"
check mutacion_sin_mas_simple_en_contraste_cae null "$(jq -c '.result.contraste.mas_simple' "$TMP/mut4.json")"

cp "$WF/build.js" "$COPIA/build.js"
sed -i "s/^const BLOQUEA = \['perdida_datos', 'seguridad', 'regresion', 'roto'\]/const BLOQUEA = ['perdida_datos', 'seguridad', 'regresion']/" "$COPIA/build.js"
printf '%s' "$(jq -nc --argjson e "$EV_VERDE" --argjson h "$ROTO" '{"evaluador:1": ($e | .hallazgos = [$h]), "arreglo:1": null}')" >"$TMP/mut3.guion"
sandbox "$COPIA" build.js "$TMP/mut3.json" --args "$SOLO_BUCLE" --guion "$TMP/mut3.guion"
check mutacion_roto_fuera_de_bloquea_es_mergeable true "$(jq '.result.mergeable' "$TMP/mut3.json")"

printf '\n%d pass, %d fail\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
