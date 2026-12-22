#!/usr/bin/env bash
# Test standalone para task-dag (olas en JSON desde un plan). Fixtures en testdata/task-dag.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DAG="${SCRIPT_DIR}/../skills/orchestrate/scripts/task-dag"
FX="${SCRIPT_DIR}/testdata/task-dag"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0
pass() { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s — %s\n' "$1" "$2"; FAIL=$((FAIL+1)); }

check_olas() { # nombre fixture esperado
  local got
  got=$("$DAG" "$FX/$2.md" 2>/dev/null | jq -c '.olas' 2>/dev/null)
  if [ "$got" = "$3" ]; then pass "$1"; else fail "$1" "esperaba $3, obtuve '$got'"; fi
}

check_olas independientes independientes '[[1,2]]'
check_olas consume consume '[[1],[2]]'
check_olas transitivo transitivo '[[1],[2],[3]]'
check_olas fichero_compartido fichero_compartido '[[1],[2]]'
check_olas mixto mixto '[[1,2],[3]]'
# T2 y T3 comparten fichero (con espacios, formato "## Task N —"); T4 consume T1 pero comparte con T3
check_olas paths_con_espacios_y_formato_antiguo espacios_antiguo '[[1,2],[3],[4]]'
check_olas fences fences '[[1,3]]'

# sin_formato: secuencial + aviso
out=$("$DAG" "$FX/sin_formato.md" 2>/dev/null)
if [ "$(jq -c .olas <<<"$out")" = "[[1],[2],[3]]" ] && jq -e '.avisos | any(startswith("DAG: secuencial ("))' <<<"$out" >/dev/null; then
  pass sin_formato
else fail sin_formato "salida: $out"; fi

# consume_inexistente
out=$("$DAG" "$FX/consume_inexistente.md" 2>/dev/null)
if [ "$(jq -c .olas <<<"$out")" = "[[1],[2],[3]]" ] && jq -e '.avisos | any(startswith("DAG: secuencial ("))' <<<"$out" >/dev/null; then
  pass consume_inexistente
else fail consume_inexistente "salida: $out"; fi

check_seq() { # nombre fixture fragmento_aviso
  local out
  out=$("$DAG" "$FX/$2.md" 2>/dev/null)
  if jq -e --arg f "$3" '.avisos | any(startswith("DAG: secuencial (") and contains($f))' <<<"$out" >/dev/null 2>&1 \
     && [ "$(jq -c '.olas | map(length) | all(. == 1)' <<<"$out")" = true ]; then
    pass "$1"
  else fail "$1" "salida: $out"; fi
}
check_seq files_sin_backticks files_sin_backticks "Files sin paths legibles"
check_olas multi_path_bullet multi_path_bullet '[[1],[2]]'
check_seq ids_duplicados ids_duplicados "duplicad"
check_olas ruta_punto_barra ruta_punto_barra '[[1],[2]]'
check_seq consumes_sin_task consumes_sin_task "Consumes"
check_olas consumes_negrita consumes_negrita '[[1],[2]]'
check_olas sufijo_linea sufijo_linea '[[1],[2]]'
check_olas dir_prefijo dir_prefijo '[[1],[2]]'

# I4: consumo hacia delante => orden topológico estable + aviso; ciclo/autoconsumo => error, olas vacías
out=$("$DAG" "$FX/reordena_sin_ciclo.md" 2>/dev/null); rc=$?
if [ "$rc" = 0 ] && [ "$(jq -c .olas <<<"$out")" = "[[2,3],[1]]" ] \
   && jq -e '.avisos | any(. == "DAG: reordenado (Task 1 consume Task 2 posterior)")' <<<"$out" >/dev/null; then
  pass reordena_sin_ciclo
else fail reordena_sin_ciclo "rc=$rc salida: $out"; fi
for c in ciclo_error autoconsumo_error; do
  out=$("$DAG" "$FX/$c.md" 2>/dev/null); rc=$?
  if [ "$rc" = 0 ] && [ "$(jq -c .olas <<<"$out")" = "[]" ] \
     && jq -e '.avisos | any(startswith("DAG: error ("))' <<<"$out" >/dev/null; then
    pass "$c"
  else fail "$c" "rc=$rc salida: $out"; fi
done

# IDs alfanuméricos (#285) y subtareas (#292): la misma regla que task-brief
plan_dag() { printf '%b' "$2" > "$TMP/$1.md"; "$DAG" "$TMP/$1.md" 2>/dev/null; }
check_plan() { # nombre plan salida_exacta
  local got; got=$(plan_dag "$1" "$2" | jq -c . 2>/dev/null)
  if [ "$got" = "$3" ]; then pass "$1"; else fail "$1" "esperaba $3, obtuve '$got'"; fi
}
F='\n\n**Files:**\n- `'
check_plan ids_alfanumericos "# P\n\n### Task 6: a${F}a\`\n\n### Task 6b: b${F}b\`\n\n**Interfaces:**\n- Consumes: x @Task 6\n\n### Task A1: c${F}c\`\n\n**Interfaces:**\n- Consumes: x @Task 6b\n\n### Task 2.1: d${F}d\`\n\n**Interfaces:**\n- Consumes: x @Task A1, y @Task 6.\n" \
  '{"olas":[[6],["6b"],["A1"],["2.1"]],"avisos":[]}'
check_plan ids_puntos_no_son_decimales "# P\n\n### Task 1.1: a${F}a\`\n\n### Task 1.10: b${F}b\`\n" '{"olas":[["1.1","1.10"]],"avisos":[]}'
check_plan encabezado_sin_id_no_es_tarea "# P\n\n### Task Overview\n\nprosa\n\n### Task 1: a${F}a\`\n" '{"olas":[[1]],"avisos":[]}'
# la subtarea aporta sus Files a la madre (Task 8 pisa `b`, que solo declara 7a) y consumirla es consumir a la madre
check_plan subtarea_en_su_madre "# P\n\n### Task 7: a${F}a\`\n\n#### Task 7a: s${F}b\`\n\n#### Task 7b: t\n\n**Interfaces:**\n- Consumes: x @Task 7a\n\n### Task 8: c${F}b\`\n\n### Task 9: d${F}d\`\n\n**Interfaces:**\n- Consumes: x @Task 7a\n" \
  '{"olas":[[7],[8,9]],"avisos":[]}'
check_plan subtarea_consume_a_su_madre "# P\\n\\n### Task 7: a${F}a\\`\\n\\n#### Task 7a: s\\n\\n**Interfaces:**\\n- Consumes: x @Task 7\\n" '{"olas":[[7]],"avisos":[]}'

# json_valido en todas las fixtures + plan sin tareas
ok=1
printf '# nada\n' > "$TMP/vacio.md"
for f in "$FX"/*.md "$TMP/vacio.md"; do
  "$DAG" "$f" 2>/dev/null | jq -e . >/dev/null 2>&1 || { ok=0; fail json_valido "$f"; }
done
[ "$ok" = 1 ] && pass json_valido

"$DAG" >/dev/null 2>&1; rc=$?
if [ "$rc" = 2 ]; then pass uso_sin_argumento; else fail uso_sin_argumento "rc=$rc"; fi
"$DAG" "$FX/no-existe.md" >/dev/null 2>&1; rc=$?
if [ "$rc" = 2 ]; then pass fichero_inexistente; else fail fichero_inexistente "rc=$rc"; fi

# --lint: válido => 0 y sin salida; un fixture por hueco => 4 y `fichero:línea — falta X`
out=$("$DAG" --lint "$FX/lint_valido.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ]; then pass lint_valido; else fail lint_valido "rc=$rc salida: $out"; fi
check_lint() { # fixture fragmento_del_hueco
  local out rc
  out=$("$DAG" --lint "$FX/lint_$1.md" 2>/dev/null); rc=$?
  if [ "$rc" = 4 ] && grep -qE "lint_$1\.md:[0-9]+ — falta .*$2" <<<"$out"; then pass "lint_$1"
  else fail "lint_$1" "rc=$rc salida: $out"; fi
}
check_lint sin_cierre "## Cierre de ola"
check_lint cierre_sin_comando "comando entre backticks"
# `## Mutación` es opcional: la mutación va apagada por defecto
out=$("$DAG" --lint "$FX/lint_sin_mutacion.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ]; then pass lint_sin_mutacion_vale; else fail lint_sin_mutacion_vale "rc=$rc salida: $out"; fi
check_lint sin_recursos "## Recursos compartidos"
check_lint sin_spec "Spec"
check_lint sin_tests "\*\*Tests:\*\* en Task 1"
check_lint tests_vacio "ítem o .ninguno"
# `Tests: n/a` sin motivo vale: `ninguno` no es una excepción que justificar
out=$("$DAG" --lint "$FX/lint_na_sin_motivo.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ]; then pass lint_na_sin_motivo_vale; else fail lint_na_sin_motivo_vale "rc=$rc salida: $out"; fi
check_lint sin_verificacion "\\*\\*Verificación:\\*\\* en Task 1"
check_lint verificacion_sin_comando "comando entre backticks en \\*\\*Verificación"
# prosa con backticks bajo el campo no es el comando: va en la línea del campo o en un bullet suyo
check_lint verificacion_prosa "comando entre backticks en \\*\\*Verificación"
# el lint ve las tareas alfanuméricas y no pide campos propios a una subtarea
sed -e 's/Task 1/Task A1/g' "$FX/lint_sin_tests.md" > "$TMP/lint_a1.md"
out=$("$DAG" --lint "$TMP/lint_a1.md" 2>/dev/null); rc=$?
if [ "$rc" = 4 ] && grep -q 'Tests:\*\* en Task A1$' <<<"$out"; then pass lint_id_alfanumerico; else fail lint_id_alfanumerico "rc=$rc salida: $out"; fi
{ cat "$FX/lint_valido.md"; ult=$(grep -oE '^### Task [0-9]+' "$FX/lint_valido.md" | tail -n 1); printf '\n#%sa: sub\n\nprosa\n' "$ult"; } > "$TMP/lint_sub.md"
out=$("$DAG" --lint "$TMP/lint_sub.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ] && grep -q '^#### Task [0-9]*a: sub' "$TMP/lint_sub.md"; then pass lint_subtarea_sin_campos; else fail lint_subtarea_sin_campos "rc=$rc salida: $out"; fi
check_lint relleno_tbd "marcador de relleno"
check_lint relleno_frase "marcador de relleno"
# Modo libre: sin **Spec:**, con ## Prior art y ## Aceptación
out=$("$DAG" --lint "$FX/lint_libre_valido.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ]; then pass lint_libre_valido; else fail lint_libre_valido "rc=$rc salida: $out"; fi
# en modo libre ## Mutación y ## Recursos compartidos son opcionales
out=$("$DAG" --lint "$FX/lint_libre_minimo.md" 2>&1); rc=$?
if [ "$rc" = 0 ] && [ -z "$out" ]; then pass lint_libre_minimo; else fail lint_libre_minimo "rc=$rc salida: $out"; fi
# --solo-ficheros ignora Consumes: transitivo.md queda en una ola si sus Files son disjuntos
a=$("$DAG" "$FX/consume.md" | jq -c '.olas | length'); b=$("$DAG" --solo-ficheros "$FX/consume.md" | jq -c '.olas | length')
if [ "$a" -gt 1 ] && [ "$b" = 1 ]; then pass solo_ficheros_ignora_consumes; else fail solo_ficheros_ignora_consumes "con=$a sin=$b"; fi
check_lint libre_sin_prior_art "## Prior art"
check_lint libre_prior_art_vacio "hallazgo con veredicto"
check_lint libre_sin_veredicto "veredicto \(adoptar"
check_lint libre_sin_aceptacion "## Aceptación"
check_lint libre_aceptacion_vacia "escenario o .n/a"
check_lint modo_desconocido "\*\*Modo:\*\* conocido"
# el modo guiado no cambia: un plan libre sin la marca sigue pidiendo Spec, y nombra la salida
out=$("$DAG" --lint "$FX/lint_sin_spec.md" 2>/dev/null)
if grep -q 'Modo:\*\* libre' <<<"$out"; then pass lint_sin_spec_nombra_modo_libre; else fail lint_sin_spec_nombra_modo_libre "$out"; fi
# el lint rojo no es el exit de uso
"$DAG" --lint >/dev/null 2>&1; rc=$?
if [ "$rc" = 2 ]; then pass lint_uso_sin_fichero; else fail lint_uso_sin_fichero "rc=$rc"; fi

printf '\n%s pass, %s fail\n' "$PASS" "$FAIL"
[ "$FAIL" = 0 ]
