#!/usr/bin/env bash
# scripts/tokens-uso.py sobre un projects dir sintético: deduplicación por
# message.id + requestId, línea corrupta, worktree sumado a su repo, sesión con
# Workflow fabrica-* marcada como fábrica y coste del Workflow sacado de sus
# agentes (no del totalTokens del registro).
set -uo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel) || exit 1
[ -n "$repo" ] || { echo "test-tokens-uso: sin raíz del repo" >&2; exit 1; }
py=python3; command -v python3 >/dev/null 2>&1 || py=python
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT

msg() { # sid cwd id req modelo in out cw cr [sidechain]
  printf '{"type":"assistant","sessionId":"%s","cwd":"%s","requestId":"%s","timestamp":"2026-12-15T10:00:00Z","isSidechain":%s,"message":{"id":"%s","model":"claude-%s","usage":{"input_tokens":%s,"output_tokens":%s,"cache_creation_input_tokens":%s,"cache_read_input_tokens":%s}}}\n' \
    "$1" "$2" "$4" "${10:-false}" "$3" "$5" "$6" "$7" "$8" "$9"
}

# S1: repo /r/a, una respuesta repetida (dos bloques de contenido) y una línea rota.
mkdir -p "$t/p/a"
{
  msg S1 /r/a m1 q1 sonnet-5-5 0 100 0 900
  msg S1 /r/a m1 q1 sonnet-5-5 0 100 0 900
  echo '{"type":"assistant","message":{"id":'
  msg S1 /r/a/.claude/worktrees/x m2 q2 fable-5-2 0 1000 0 9000
} > "$t/p/a/S1.jsonl"

# S2: repo /r/b con un Workflow fabrica-build de dos agentes.
mkdir -p "$t/p/b/S2/workflows" "$t/p/b/S2/subagents/workflows/wf_1"
msg S2 /r/b m3 q3 opus-5-5 0 10 0 90 > "$t/p/b/S2.jsonl"
cat > "$t/p/b/S2/workflows/wf_1.json" <<'EOF'
{"runId":"wf_1","workflowName":"fabrica-build","startTime":1797325200000,"status":"completed","totalTokens":7,
 "workflowProgress":[{"type":"workflow_agent","agentId":"aa","label":"evaluador:1"},{"type":"workflow_agent","agentId":"bb","label":"tarea:t1"}]}
EOF
{ msg S2 /r/b m4 q4 fable-5-2 0 0 0 1000 true; msg S2 /r/b m5 q5 fable-5-2 0 0 0 3000 true; } > "$t/p/b/S2/subagents/workflows/wf_1/agent-aa.jsonl"
msg S2 /r/b m6 q6 sonnet-5-5 0 0 0 500 true > "$t/p/b/S2/subagents/workflows/wf_1/agent-bb.jsonl"
# S3: solo trabaja en un worktree de /r/c, sin requests en /r/c: el worktree se suma igual.
mkdir -p "$t/p/c"
msg S3 /r/c/.claude/worktrees/y m7 q7 sonnet-5-5 0 0 0 156 > "$t/p/c/S3.jsonl"
touch -d 2026-12-16 "$t"/p/*/*.jsonl "$t"/p/b/S2/subagents/workflows/wf_1/*.jsonl

out=$(CLAUDE_PROJECTS_DIR="$t/p" TZ=UTC "$py" "$repo/scripts/tokens-uso.py" --desde 2026-12-14 --hasta 2026-12-21 \
  --por proyecto --por fabrica --por rol-modelo --por runs 2>&1); rc=$?
[ "$rc" -eq 0 ] || { echo "$out"; echo "FAIL: exit $rc"; exit 1; }

fallos=0
espera() { grep -qE -- "$1" <<<"$out" || { echo "FAIL: falta /$1/"; fallos=$((fallos+1)); }; }
# 1.000 + 10.000 (S1, el duplicado no cuenta) + 100 (S2) + 4.500 (agentes) + 156 (S3) = 15.756
espera '^2026-12-14 → 2026-12-21: 0\.0 M en 7 requests'
espera '^/r/a +0\.0 M +70%'          # 11.000: el worktree suma a /r/a
espera '^/r/c +0\.0 M +1%'           # sin requests en /r/c, solo en su worktree
espera '^/r/b +0\.0 M +29%'
espera '^con fábrica +0\.0 M +29% .* 4 *$'   # S2 entera, por su Workflow fabrica-build
espera '^evaluador / fable-5-2 +1 '
espera '^tarea / sonnet-5-5 +1 '
espera '^fabrica-build +1 +2\.0 '     # dos agentes; el registro dice 7 tokens
[ "$fallos" -eq 0 ] || { echo "$out"; exit 1; }
echo "test-tokens-uso: ok"
