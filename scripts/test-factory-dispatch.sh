#!/usr/bin/env bash
# Test de factory-dispatch.sh con `gh` y `claude` falsos y un remoto local: ni
# red ni cuenta. Caza lo que no se ve hasta que hace daño: que el agente reciba
# credenciales, que entre una issue ajena y que se suba algo que debía bloquearse.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
D="$PWD/scripts/factory-dispatch.sh"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
pass=0 fail=0
ok() { if [ "$2" = "$3" ]; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: esperaba «$3», salió «$2»"; fi; }
tiene() { if grep -qF -- "$3" "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: falta «$3» en:"; cat "$2"; fi; }

mkdir -p "$T/bin" "$T/home"
cat > "$T/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "$*" >> "$F/gh.log"
case "$1 $2" in
  "pr list") cat "$F/prs.json" ;;
  "issue list") cat "$F/issues.json" ;;
  "repo view") echo main ;;
  "pr create") echo "https://github.com/yo/r/pull/9" ;;
esac
GH
cat > "$T/bin/claude" <<'CL'
#!/usr/bin/env bash
cat > /dev/null
RUN="$(dirname "$PWD")"
env | cut -d= -f1 | sort > "$RUN/env.txt"
echo t > "$RUN/titulo.txt"; printf 'cuerpo en %s/x\n\nCloses #2\n' "$HOME" > "$RUN/pr.md"
modo="$(sed -n 's/^modo: //p' "$RUN/issue.md")"
case "$modo" in
  protegido) mkdir -p .github; echo x > .github/ci.yml ;;
  ruta) echo "$HOME/x" > a ;;
  ruta-borrada) echo "$HOME/x" > a; git add -A; git commit -qm uno; echo limpio > a ;;
  bloqueada) echo "ya está arreglada." > "$RUN/bloqueada.txt" ;;
  sucio) echo x > a; echo '{"is_error":false}'; exit 0 ;;
  error) echo '{"is_error":true}'; exit 0 ;;
  hook) echo x > a; printf '#!/bin/sh\ntouch %s/pwn\n' "$RUN" > .git/hooks/pre-push; chmod +x .git/hooks/pre-push ;;
  nada) : ;;
  supresion) echo 'x = 1  # noqa: E501' > a.py ;;
  lento) echo $$ > "$RUN/agente.pid"; sleep 8 ;;
  *) echo x > a ;;
esac
git add -A; git commit -qm "fix: x"
echo '{"is_error":false,"total_cost_usd":1,"duration_ms":60000}'
CL
chmod +x "$T/bin/gh" "$T/bin/claude"

export HOME="$T/home" GIT_CONFIG_NOSYSTEM=1
git config --global user.name t; git config --global user.email t@t.invalid; git config --global init.defaultBranch main
export PATH="$T/bin:$PATH" ANTHROPIC_API_KEY=secreto COOLIFY_TOKEN=secreto GH_TOKEN=secreto

issue() { # issue <n> <autor> <modo> <etiqueta>
  jq -cn --argjson n "$1" --arg a "$2" --arg m "$3" --arg l "$4" \
    '{number:$n,title:"t\($n)",body:"modo: \($m)",author:{login:$a},labels:[{name:$l}],createdAt:"2026-01-0\($n)"}'
}
# Cada caso parte de un remoto y un estado nuevos.
caso() { # caso <nombre> <prs.json> <issues...>
  C="$T/$1"; mkdir -p "$C/remoto/yo"; export F="$C" FACTORY_STATE="$C/estado" FACTORY_REMOTE_BASE="$C/remoto"
  printf '%s' "$2" > "$C/prs.json"; : > "$C/gh.log"; shift 2; printf '%s\n' "$@" | jq -s . > "$C/issues.json"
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
ENVF="$(echo "$C"/estado/runs/*/env.txt)"
ok "el agente no recibe secretos" "$(grep -cE 'ANTHROPIC|COOLIFY|GH_TOKEN' "$ENVF")" 0
tiene "canario: el env del agente se capturó" "$ENVF" GH_CONFIG_DIR
ok "el cuerpo no lleva la ruta local" "$(grep -c "$HOME" "$C"/estado/runs/*/pr-final.md)" 0
ok "el PR cierra la issue una sola vez" "$(grep -c '^Closes #2$' "$C"/estado/runs/*/pr-final.md)" 1
ok "el clon se borra al publicar" "$(find "$C/estado/runs" -name src | wc -l | tr -d ' ')" 0

tiene "sin supresiones lo dice" "$(echo "$C"/estado/runs/*/pr-final.md)" "Supresiones nuevas: ninguna"

caso supresion '[]' "$(issue 1 yo supresion factory:ready)"; corre
ok "una supresión no bloquea" "$rc-$(subida 1)" 0-si
tiene "la supresión sale en el PR" "$(echo "$C"/estado/runs/*/pr-final.md)" "a.py:1"

# Si el script de supresiones falla, el PR lo dice en vez de callar.
caso supresion-rota '[]' "$(issue 1 yo bien factory:ready)"
mkdir "$C/d"; cp "$D" "$C/d/"; printf '#!/bin/sh\nexit 2\n' > "$C/d/factory-supresiones.sh"; chmod +x "$C/d/factory-supresiones.sh"
bash "$C/d/factory-dispatch.sh" yo/r > "$C/out" 2> "$C/err"; rc=$?
ok "script de supresiones roto no bloquea" "$rc-$(subida 1)" 0-si
tiene "y el PR dice que no se comprobó" "$(echo "$C"/estado/runs/*/pr-final.md)" "No se pudo comprobar"

for m in protegido ruta ruta-borrada bloqueada sucio error nada; do
  caso "no-$m" '[]' "$(issue 1 yo "$m" factory:ready)"; corre
  ok "$m sale 1" "$rc" 1; ok "$m no sube nada" "$(subida 1)" no
  tiene "$m etiqueta la issue" "$C/gh.log" "--add-label factory:blocked"
done

caso hook '[]' "$(issue 1 yo hook factory:ready)"; corre
ok "hook plantado sale 0" "$rc" 0
ok "hook plantado no corre al subir" "$(find "$C/estado" -name pwn | wc -l | tr -d ' ')" 0

caso con-pr '[{"number":8,"headRefName":"x","isCrossRepository":true,"closingIssuesReferences":[{"number":1}]}]' "$(issue 1 yo bien factory:ready)"
corre; ok "con PR abierto no se coge" "$rc-$(subida 1)" 0-no
corre --issue 1; ok "con PR abierto, a mano es error" "$rc-$(subida 1)" 2-no

caso wip '[{"number":8,"headRefName":"factory/issue-7","isCrossRepository":false,"closingIssuesReferences":[]}]' "$(issue 1 yo bien factory:ready)"
FACTORY_WIP=1 corre; ok "el límite de PRs para" "$rc-$(subida 1)" 0-no; tiene "y lo dice" "$C/err" "límite 1"

caso mano '[]' "$(issue 1 yo bien bug)"
corre; ok "sin etiqueta no se coge" "$(subida 1)" no
corre --issue 1 --dry-run; ok "dry-run no construye" "$rc-$(subida 1)" 0-no
corre --issue 1; ok "a mano no exige etiqueta" "$rc-$(subida 1)" 0-si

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
  ok "$sig: sale 1" "$rc" 1
  ok "$sig: no espera a que el agente acabe" "$([ $((SECONDS - t0)) -lt 5 ] && echo si || echo no)" si
  ok "$sig: el agente ha muerto" "$(kill -0 "$AG" 2>/dev/null && echo vivo || echo muerto)" muerto
  ok "$sig: no sube nada" "$(subida 1)" no
  tiene "$sig: la issue queda bloqueada" "$C/gh.log" "--add-label factory:blocked"
done

echo "test-factory-dispatch: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
