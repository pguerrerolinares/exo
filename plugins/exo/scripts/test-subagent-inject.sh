#!/usr/bin/env bash
# Test standalone para subagent-inject.sh (adaptador SubagentStart, A1 spec §5.2).
# Never-break: exit 0 SIEMPRE. Politica de profundidad v1: spawnDepth>1 => no inyecta;
# meta ausente/sin match => inyecta (default never-break).
# Fixtures en mktemp -d; nunca toca ~/.exo/state/reflex-log.jsonl ni ~/.claude/projects reales.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ADAPTER="${SCRIPT_DIR}/subagent-inject.sh"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0

pass() { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s — %s\n' "$1" "$2"; FAIL=$((FAIL+1)); }

contains()     { case "$1" in *"$2"*) return 0 ;; *) return 1 ;; esac; }

# --- KB fixture mínima (compose-inject real la usará) ---
KB="$TMP/kb"
mkdir -p "$KB/core" "$KB/projects"
cat > "$KB/core/core-index.md" <<'EOF'
# Core Index (fixture)

## Doctrina compacta
- bullet de doctrina compacta fixture.

## Cores
- core-a: nota core A fixture.
EOF
cat > "$KB/projects/proj.md" <<'EOF'
# Título Proyecto Fixture
Contenido de relleno.
EOF

PAYLOAD1='{"session_id":"test-sid","agent_id":"a1b2","agent_type":"general-purpose","hook_event_name":"SubagentStart","cwd":"/tmp"}'
NO_PROJECTS="$TMP/no-existe-projects"

# =========================================================================
# Caso 1: payload SubagentStart fixture + compose-inject real + KB fixture
# (vía REFLEX_INJECT_KB) ⇒ stdout JSON válido, additionalContext no vacío
# con el header, log gana 1 línea inject-emitted con type=general-purpose
# y bytes=.
# =========================================================================
{
  LOG1="$TMP/log1.jsonl"
  : > "$LOG1"
  OUT1="$(printf '%s' "$PAYLOAD1" | REFLEX_LOG_FILE="$LOG1" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$NO_PROJECTS" "$ADAPTER")"
  EC1=$?
  CTX1="$(printf '%s' "$OUT1" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
  LOGLINES1="$(wc -l < "$LOG1" | tr -d ' ')"
  LOGLINE1="$(tail -1 "$LOG1")"
  PAYLOADFIELD1="$(printf '%s' "$LOGLINE1" | jq -r '.payload // empty' 2>/dev/null)"
  if [ $EC1 -eq 0 ] \
     && printf '%s' "$OUT1" | jq . >/dev/null 2>&1 \
     && [ -n "$CTX1" ] \
     && contains "$CTX1" "=== Contexto inyectado" \
     && [ "$LOGLINES1" -eq 1 ] \
     && [ "$(printf '%s' "$LOGLINE1" | jq -r '.reflex')" = "inject-emitted" ] \
     && contains "$PAYLOADFIELD1" "type=general-purpose" \
     && contains "$PAYLOADFIELD1" "bytes="; then
    pass "caso1: payload general-purpose ⇒ JSON+additionalContext+log inject-emitted"
  else
    fail "caso1: payload general-purpose ⇒ JSON+additionalContext+log inject-emitted" \
      "ec=$EC1 out=$OUT1 loglines=$LOGLINES1 logline=$LOGLINE1"
  fi
}

# =========================================================================
# Caso 2: profundidad — fixture .meta.json con spawnDepth:2 en
# <projects>/x/test-sid/subagents/agent-a1b2.meta.json (REFLEX_PROJECTS_DIR)
# ⇒ stdout VACÍO, exit 0, línea inject-skipped-depth en el log.
# =========================================================================
{
  LOG2="$TMP/log2.jsonl"
  : > "$LOG2"
  PROJ2="$TMP/projects2"
  mkdir -p "$PROJ2/x/test-sid/subagents"
  cat > "$PROJ2/x/test-sid/subagents/agent-a1b2.meta.json" <<'EOF'
{"spawnDepth":2}
EOF
  OUT2="$(printf '%s' "$PAYLOAD1" | REFLEX_LOG_FILE="$LOG2" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$PROJ2" "$ADAPTER")"
  EC2=$?
  LOGLINES2="$(wc -l < "$LOG2" | tr -d ' ')"
  LOGLINE2="$(tail -1 "$LOG2")"
  if [ $EC2 -eq 0 ] && [ -z "$OUT2" ] \
     && [ "$LOGLINES2" -eq 1 ] \
     && [ "$(printf '%s' "$LOGLINE2" | jq -r '.reflex')" = "inject-skipped-depth" ]; then
    pass "caso2: spawnDepth:2 ⇒ stdout vacío, exit0, log inject-skipped-depth"
  else
    fail "caso2: spawnDepth:2 ⇒ stdout vacío, exit0, log inject-skipped-depth" \
      "ec=$EC2 out=$OUT2 loglines=$LOGLINES2 logline=$LOGLINE2"
  fi
}

# =========================================================================
# Caso 3: meta ausente (sin match para session_id/agent_id) ⇒ inyecta —
# el default never-break.
# =========================================================================
{
  LOG3="$TMP/log3.jsonl"
  : > "$LOG3"
  PROJ3="$TMP/projects3"
  mkdir -p "$PROJ3/x/other-sid/subagents"
  OUT3="$(printf '%s' "$PAYLOAD1" | REFLEX_LOG_FILE="$LOG3" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$PROJ3" "$ADAPTER")"
  EC3=$?
  CTX3="$(printf '%s' "$OUT3" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
  if [ $EC3 -eq 0 ] && [ -n "$CTX3" ] && contains "$CTX3" "=== Contexto inyectado"; then
    pass "caso3: meta ausente/sin match ⇒ inyecta por defecto (never-break)"
  else
    fail "caso3: meta ausente/sin match ⇒ inyecta por defecto (never-break)" "ec=$EC3 out=$OUT3"
  fi
}

# =========================================================================
# Caso 4: componedor roto (REFLEX_INJECT_PROFILES=/dev/null) ⇒ stdout
# vacío, exit 0, línea inject-failed en el log.
# =========================================================================
{
  LOG4="$TMP/log4.jsonl"
  : > "$LOG4"
  OUT4="$(printf '%s' "$PAYLOAD1" | REFLEX_LOG_FILE="$LOG4" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$NO_PROJECTS" REFLEX_INJECT_PROFILES="/dev/null" "$ADAPTER")"
  EC4=$?
  LOGLINES4="$(wc -l < "$LOG4" | tr -d ' ')"
  LOGLINE4="$(tail -1 "$LOG4")"
  if [ $EC4 -eq 0 ] && [ -z "$OUT4" ] \
     && [ "$LOGLINES4" -eq 1 ] \
     && [ "$(printf '%s' "$LOGLINE4" | jq -r '.reflex')" = "inject-failed" ]; then
    pass "caso4: REFLEX_INJECT_PROFILES=/dev/null ⇒ stdout vacío, exit0, log inject-failed"
  else
    fail "caso4: REFLEX_INJECT_PROFILES=/dev/null ⇒ stdout vacío, exit0, log inject-failed" \
      "ec=$EC4 out=$OUT4 loglines=$LOGLINES4 logline=$LOGLINE4"
  fi
}

# =========================================================================
# Caso 5: payload sin agent_type ⇒ stdout vacío, exit 0, línea inject-abstained
# en el log (I8: never-break no es SILENCIOSO — queda rastro para el gate/distill).
# =========================================================================
{
  LOG5="$TMP/log5.jsonl"
  : > "$LOG5"
  PAYLOAD5='{"session_id":"test-sid","agent_id":"a1b2","hook_event_name":"SubagentStart","cwd":"/tmp"}'
  OUT5="$(printf '%s' "$PAYLOAD5" | REFLEX_LOG_FILE="$LOG5" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$NO_PROJECTS" "$ADAPTER")"
  EC5=$?
  LOGLINES5="$(wc -l < "$LOG5" | tr -d ' ')"
  LOGLINE5="$(tail -1 "$LOG5")"
  if [ $EC5 -eq 0 ] && [ -z "$OUT5" ] \
     && [ "$LOGLINES5" -eq 1 ] \
     && [ "$(printf '%s' "$LOGLINE5" | jq -r '.reflex')" = "inject-abstained" ]; then
    pass "caso5: sin agent_type ⇒ stdout vacío, exit0, log inject-abstained"
  else
    fail "caso5: sin agent_type ⇒ stdout vacío, exit0, log inject-abstained" \
      "ec=$EC5 out=$OUT5 loglines=$LOGLINES5 logline=$LOGLINE5"
  fi
}

# =========================================================================
# Caso 6: el JSON de salida del caso 1 pasa
# jq -e '.hookSpecificOutput.hookEventName=="SubagentStart"'.
# =========================================================================
{
  if printf '%s' "$OUT1" | jq -e '.hookSpecificOutput.hookEventName=="SubagentStart"' >/dev/null 2>&1; then
    pass "caso6: hookEventName==SubagentStart en el JSON del caso1"
  else
    fail "caso6: hookEventName==SubagentStart en el JSON del caso1" "out=$OUT1"
  fi
}


# =========================================================================
# Caso 7: perfil `reducido` (agent_type exo:executor) SIN KB resoluble ⇒
# el bloque compuesto es solo la cabecera (71B) — inject-emitted se loguea
# igual (contrato: el hook nunca deja de responder), pero además debe
# quedar una línea inject-empty distinguiendo "compuse solo cabecera" de
# "compuse contenido real" (docs/backlog.md: "inject-emitted se emite
# aunque no se inyecte nada").
# =========================================================================
{
  LOG7="$TMP/log7.jsonl"
  : > "$LOG7"
  FAKEBIN7="$TMP/fakebin7"
  mkdir -p "$FAKEBIN7"
  # `exo` deliberadamente roto: fuerza a compose-inject.sh a resolver KB=""
  # por la vía real (exo config --json falla), sin depender de si esta
  # máquina tiene exo instalado de verdad.
  cat > "$FAKEBIN7/exo" <<'EOF'
#!/usr/bin/env bash
exit 1
EOF
  chmod +x "$FAKEBIN7/exo"
  PAYLOAD7='{"session_id":"test-sid","agent_id":"aE1","agent_type":"exo:executor","hook_event_name":"SubagentStart","cwd":"/tmp"}'
  OUT7="$(printf '%s' "$PAYLOAD7" | REFLEX_LOG_FILE="$LOG7" REFLEX_PROJECTS_DIR="$NO_PROJECTS" EXO_KB='' REFLEX_CANARY_FILE="$TMP/no-canary" PATH="$FAKEBIN7:$PATH" "$ADAPTER")"
  EC7=$?
  CTX7="$(printf '%s' "$OUT7" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
  EVENTOS7="$(jq -r '.reflex' "$LOG7" 2>/dev/null | tr '\n' ',')"
  if [ $EC7 -eq 0 ] && [ "$CTX7" = "=== Contexto inyectado (reflex, PARCIAL — no sustituye tu brief) ===" ] \
     && printf '%s' "$EVENTOS7" | grep -q 'inject-emitted' \
     && printf '%s' "$EVENTOS7" | grep -q 'inject-empty'; then
    pass "caso7: perfil reducido sin KB ⇒ solo cabecera ⇒ inject-emitted Y inject-empty"
  else
    fail "caso7: perfil reducido sin KB ⇒ solo cabecera ⇒ inject-emitted Y inject-empty" \
      "ec=$EC7 ctx='$CTX7' eventos=$EVENTOS7"
  fi
}

# =========================================================================
# Caso 8 (#116): el cwd del payload llega a `exo rules --cwd` y las reglas
# duras del repo entran en el additionalContext del subagente.
# =========================================================================
{
  LOG8="$TMP/log8.jsonl"
  FAKEBIN8="$TMP/fakebin8"
  ARGS8="$TMP/args8"
  mkdir -p "$FAKEBIN8"
  cat > "$FAKEBIN8/exo" <<FAKE
#!/usr/bin/env bash
[ "\$1" = rules ] || exit 1
printf '%s\n' "\$*" > "$ARGS8"
echo '{"schema_version":2,"command":"rules","data":{"status":"ok","repo":"r","rules":["REGLA-PAYLOAD"]}}'
FAKE
  chmod +x "$FAKEBIN8/exo"
  PAYLOAD8='{"session_id":"test-sid","agent_id":"aR1","agent_type":"exo:executor","hook_event_name":"SubagentStart","cwd":"/tmp/repo-y"}'
  OUT8="$(printf '%s' "$PAYLOAD8" | REFLEX_LOG_FILE="$LOG8" REFLEX_PROJECTS_DIR="$NO_PROJECTS" EXO_KB='' REFLEX_CANARY_FILE="$TMP/no-canary" PATH="$FAKEBIN8:$PATH" "$ADAPTER")"
  CTX8="$(printf '%s' "$OUT8" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
  if contains "$CTX8" "## Reglas duras del proyecto" && contains "$CTX8" "- REGLA-PAYLOAD" \
     && contains "$(cat "$ARGS8" 2>/dev/null)" "--cwd /tmp/repo-y" \
     && ! jq -r '.reflex' "$LOG8" 2>/dev/null | grep -q 'inject-empty'; then
    pass "caso8: cwd del payload ⇒ exo rules --cwd ⇒ reglas en additionalContext"
  else
    fail "caso8: cwd del payload ⇒ exo rules --cwd ⇒ reglas en additionalContext" "ctx='$CTX8' args=$(cat "$ARGS8" 2>/dev/null)"
  fi
}

# =========================================================================
# Caso 9: el cap final trunca rutas() ⇒ los eventos que loguea
# compose-inject.sh (inject-truncated) llevan session_id/agent_id del
# payload. Antes salían solo con {agent_type}: 184 eventos de producción
# imposibles de casar con su sesión y confundibles con ruido de tests.
# =========================================================================
{
  KB9="$TMP/kb9"
  mkdir -p "$KB9/core"
  i=1
  while [ "$i" -le 40 ]; do
    printf '# Título Largo De Prueba Numero %d\nRelleno.\n' "$i" \
      > "$KB9/core/archivo-de-prueba-numero-$i-con-nombre-razonablemente-largo-para-forzar-el-corte.md"
    i=$((i+1))
  done
  LOG9="$TMP/log9.jsonl"
  : > "$LOG9"
  PAYLOAD9='{"session_id":"sid-9","agent_id":"aid-9","agent_type":"Explore","hook_event_name":"SubagentStart","cwd":"/tmp"}'
  printf '%s' "$PAYLOAD9" | REFLEX_LOG_FILE="$LOG9" REFLEX_INJECT_KB="$KB9" REFLEX_PROJECTS_DIR="$NO_PROJECTS" \
    REFLEX_CANARY_FILE="$TMP/no-canary" "$ADAPTER" >/dev/null
  LINEA9="$(grep '"reflex":"inject-truncated"' "$LOG9" 2>/dev/null | tail -1)"
  if [ -n "$LINEA9" ] \
     && [ "$(printf '%s' "$LINEA9" | jq -r '.session_id')" = "sid-9" ] \
     && [ "$(printf '%s' "$LINEA9" | jq -r '.agent_id')" = "aid-9" ] \
     && [ "$(printf '%s' "$LINEA9" | jq -r '.agent_type')" = "Explore" ]; then
    pass "caso9: inject-truncated hereda session_id/agent_id del payload"
  else
    fail "caso9: inject-truncated hereda session_id/agent_id del payload" "log=$(cat "$LOG9" 2>/dev/null)"
  fi
}

# =========================================================================
# Caso 10: agent_type workflow-subagent de extremo a extremo ⇒ el
# additionalContext no lleva la doctrina de ejecutor (perfil reducido).
# =========================================================================
{
  PAYLOAD10='{"session_id":"sid-10","agent_id":"aid-10","agent_type":"workflow-subagent","hook_event_name":"SubagentStart","cwd":"/tmp"}'
  OUT10="$(printf '%s' "$PAYLOAD10" | REFLEX_LOG_FILE="$TMP/log10.jsonl" REFLEX_INJECT_KB="$KB" REFLEX_PROJECTS_DIR="$NO_PROJECTS" REFLEX_CANARY_FILE="$TMP/no-canary" "$ADAPTER")"
  EC10=$?
  CTX10="$(printf '%s' "$OUT10" | jq -r '.hookSpecificOutput.additionalContext // empty' 2>/dev/null)"
  if [ $EC10 -eq 0 ] && contains "$CTX10" "=== Contexto inyectado" \
     && ! contains "$CTX10" "Eres un ejecutor"; then
    pass "caso10: workflow-subagent ⇒ additionalContext sin doctrina de ejecutor"
  else
    fail "caso10: workflow-subagent ⇒ additionalContext sin doctrina de ejecutor" "ec=$EC10 ctx='$CTX10'"
  fi
}

echo ""
TOTAL=$((PASS+FAIL))
echo "=== Resultado: ${PASS}/${TOTAL} pasaron ==="
[ $FAIL -eq 0 ] && exit 0 || exit 1
