#!/usr/bin/env bash
# Test standalone para kb-nube.sh: repos git reales y un origin local.
set -uo pipefail
SCRIPT="$(cd "$(dirname "$0")" && pwd)/kb-nube.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
export GIT_CONFIG_GLOBAL="$TMP/gitconfig" GIT_CONFIG_SYSTEM=/dev/null
git config --global user.name t
git config --global user.email t@t.local
git config --global init.defaultBranch main

PASS=0
FAIL=0
ok() { # <nombre> <comando...>
  local n="$1"; shift
  if "$@"; then printf '[PASS] %s\n' "$n"; PASS=$((PASS+1))
  else printf '[FAIL] %s — rc=%s out=%s\n' "$n" "${RC:-}" "${OUT:-}"; FAIL=$((FAIL+1)); fi
}
corre() { OUT="$(CLAUDE_CODE_REMOTE=true "$SCRIPT" "$@" 2>&1)"; RC=$?; }
contiene() { case "$OUT" in *"$1"*) return 0 ;; *) return 1 ;; esac; }
remoto() { git -C "$TMP/origin.git" rev-parse -q --verify "refs/heads/$1" 2>/dev/null; }
commit() { git -C "$1" commit -q --no-verify --allow-empty -m "$2"; }
clona() { rm -rf "$TMP/kb"; git clone -q "$@" "file://$TMP/origin.git" "$TMP/kb"; }

git init -q "$TMP/semilla"
for i in 1 2 3; do commit "$TMP/semilla" "c$i"; done
git clone -q --bare "$TMP/semilla" "$TMP/origin.git"
MAIN="$(remoto main)"

clona --depth 1
OUT="$(env -u CLAUDE_CODE_REMOTE "$SCRIPT" sube "$TMP/kb" 2>&1)"; RC=$?
ok "fuera de la nube: rc 3 y no toca nada" test "$RC" -eq 3 -a ! -e "$TMP/kb/.git/hooks/pre-commit"

git -C "$TMP/kb" switch -q -c claude/s1
corre sube "$TMP/kb"
ok "sube sin gate: bloqueado" test "$RC" -eq 1
ok "sube sin gate: lo dice" contiene BLOQUEADO
ok "sube sin gate: nada en origin" test -z "$(remoto claude/s1)"

corre prepara "$TMP/kb"
ok "prepara: rc 0" test "$RC" -eq 0
ok "prepara: gate ejecutable" test -x "$TMP/kb/.git/hooks/pre-commit"
ok "prepara: historial completo" test "$(git -C "$TMP/kb" rev-list --count HEAD)" -eq 3
ok "prepara: conserva la rama de sesión" test "$(git -C "$TMP/kb" branch --show-current)" = claude/s1

# El gate instalado es el de verdad: sin exo ejecutable falla en cerrado.
OUT="$(EXO_BIN="$TMP/no-existe" git -C "$TMP/kb" commit --allow-empty -m x 2>&1)"; RC=$?
ok "el gate instalado muerde" test "$RC" -ne 0

commit "$TMP/kb" nota
corre sube "$TMP/kb"
ok "sube: rc 0" test "$RC" -eq 0
ok "sube: la rama llega a origin" test "$(remoto claude/s1)" = "$(git -C "$TMP/kb" rev-parse HEAD)"

# Lo que el gate rechaza se queda sin commitear: `sube` no puede darlo por subido.
git -C "$TMP/kb" switch -q -c claude/s2
echo x >"$TMP/kb/rechazada.md"
git -C "$TMP/kb" add rechazada.md
corre sube "$TMP/kb"
ok "sin commit nuevo: falla" test "$RC" -eq 1
ok "sin commit nuevo: nombra lo pendiente" contiene rechazada.md
ok "sin commit nuevo: no crea la rama en origin" test -z "$(remoto claude/s2)"
commit "$TMP/kb" otra
echo y >"$TMP/kb/suelta.md"
corre sube "$TMP/kb"
ok "commit nuevo y algo pendiente: sube lo commiteado" test "$(remoto claude/s2)" = "$(git -C "$TMP/kb" rev-parse HEAD)"
ok "commit nuevo y algo pendiente: falla" test "$RC" -eq 1
ok "commit nuevo y algo pendiente: lo nombra" contiene suelta.md
rm "$TMP/kb/suelta.md"
corre sube "$TMP/kb"
ok "ya subido: falla y dice que no hay nada nuevo" test "$RC" -eq 1
# Otra sesión sube a una rama que este clon no conoce: no estorba.
git clone -q "file://$TMP/origin.git" "$TMP/tercero"
git -C "$TMP/tercero" switch -q -c zz-ajena
commit "$TMP/tercero" ajeno
git -C "$TMP/tercero" push -q -u origin zz-ajena
commit "$TMP/kb" mas
corre sube "$TMP/kb"
ok "rama ajena desconocida en origin: sube igual" test "$RC" -eq 0 -a "$(remoto claude/s2)" = "$(git -C "$TMP/kb" rev-parse HEAD)"
git -C "$TMP/kb" switch -q claude/s1

chmod -x "$TMP/kb/.git/hooks/pre-commit"
corre sube "$TMP/kb"
ok "gate sin bit de ejecución: bloqueado" test "$RC" -eq 1
corre prepara "$TMP/kb"
ok "prepara repara el gate sin bit" test -x "$TMP/kb/.git/hooks/pre-commit"

git -C "$TMP/kb" switch -q main
corre sube "$TMP/kb"
ok "en main: bloqueado" test "$RC" -eq 1
corre prepara "$TMP/kb"
ok "prepara en main: crea rama claude/kb-*" contiene claude/kb-
ok "main de origin intacto" test "$(remoto main)" = "$MAIN"

# El pre-push frena un push a mano a la principal, se nombre como se nombre.
commit "$TMP/kb" amano
empuja() { OUT="$(git -C "$TMP/kb" push origin "$@" 2>&1)"; RC=$?; }
empuja HEAD:main
ok "pre-push: main bloqueada" test "$RC" -ne 0 -a "$(remoto main)" = "$MAIN"
ok "pre-push: dice por qué" contiene "rama principal de la KB"
empuja HEAD:refs/heads/claude/a-mano HEAD:main
ok "pre-push: main entre varias refs, no sube ninguna" test "$RC" -ne 0 -a -z "$(remoto claude/a-mano)"
empuja HEAD:refs/heads/claude/a-mano
ok "pre-push: otra rama pasa" test "$RC" -eq 0 -a -n "$(remoto claude/a-mano)"

git -C "$TMP/origin.git" branch trunk main
git -C "$TMP/origin.git" symbolic-ref HEAD refs/heads/trunk
clona
"$SCRIPT" >/dev/null 2>&1
corre prepara "$TMP/kb"
TRUNK="$(remoto trunk)"
commit "$TMP/kb" amano
empuja HEAD:trunk
ok "pre-push: rama por defecto con otro nombre, bloqueada" test "$RC" -ne 0 -a "$(remoto trunk)" = "$TRUNK"
git -C "$TMP/kb" switch -q trunk
corre sube "$TMP/kb"
ok "rama por defecto con otro nombre: bloqueado" test "$RC" -eq 1

# Otro clon adelanta la rama: no se fuerza.
git -C "$TMP/kb" switch -q -c claude/s1 origin/claude/s1
git clone -q "file://$TMP/origin.git" "$TMP/otro"
git -C "$TMP/otro" switch -q claude/s1
commit "$TMP/otro" ajeno
git -C "$TMP/otro" push -q
AJENO="$(remoto claude/s1)"
commit "$TMP/kb" propio
corre sube "$TMP/kb"
ok "rama adelantada por otro: falla y no pisa" test "$RC" -eq 1 -a "$(remoto claude/s1)" = "$AJENO"
ok "push rechazado: avisa de que sigue en local" contiene "SOLO en este contenedor"

clona
mkdir -p "$TMP/kb/.git/hooks"
printf '#!/bin/sh\necho ajeno\n' >"$TMP/kb/.git/hooks/pre-commit"
corre prepara "$TMP/kb"
ok "pre-commit ajeno: no lo pisa" test "$RC" -eq 1 -a "$(tail -1 "$TMP/kb/.git/hooks/pre-commit")" = "echo ajeno"

clona
mkdir -p "$TMP/kb/.git/hooks"
printf '#!/bin/sh\necho ajeno\n' >"$TMP/kb/.git/hooks/pre-push"
corre prepara "$TMP/kb"
ok "pre-push ajeno: no lo pisa, avisa y sigue" test "$RC" -eq 0 -a "$(tail -1 "$TMP/kb/.git/hooks/pre-push")" = "echo ajeno"
ok "pre-push ajeno: lo dice" contiene "pre-push ajeno"

printf '\n%s PASS, %s FAIL\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
