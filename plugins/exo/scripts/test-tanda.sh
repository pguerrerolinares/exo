#!/usr/bin/env bash
# Test de `tanda`. Git de verdad (un origin bare con refs/pull/*) y un `gh` falso que mergea y
# actualiza ramas en ese origin: los padres y los árboles que comprueba el script son reales.
set -uo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
TANDA="${SCRIPT_DIR}/../skills/coordinate/scripts/tanda"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
PASS=0; FAIL=0
pass() { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s — %s\n' "$1" "$2"; FAIL=$((FAIL+1)); }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null TANDA_PAUSA=0 TANDA_MAX=5 TANDA_GRACIA=0
G() { git -c user.name=t -c user.email=t@t.local "$@"; }

# gh falso. Estado en $FAKE/<n>/: state draft base rama merge checks (líneas «bucket nombre»).
# $FAKE/estricto: tras cada merge, los demás PR quedan BEHIND.
mkdir -p "$TMP/bin"
cat > "$TMP/bin/gh" <<'GH'
#!/usr/bin/env bash
set -u
echo "$*" >> "$FAKE/llamadas"
o() { git --git-dir="$ORIGIN" -c user.name=t -c user.email=t@t.local "$@"; }
[ "$1" = repo ] && { echo "main $(cat "$FAKE/admite" 2>/dev/null || echo true)"; exit 0; }
[ "$1" = api ] && { [ -e "$FAKE/estricto" ] || exit 1; echo true; exit 0; }
if [ -s "$FAKE/caidas" ] && [ -e "$FAKE/caido" ]; then sed -i.b 1d "$FAKE/caidas"; echo 502 >&2; exit 1; fi
n="$3"; d="$FAKE/$n"
[ -d "$d" ] || { echo "no existe" >&2; exit 1; }
r="$(cat "$d/rama")"
case "$2" in
  view) echo "hint: pista de gh" >&2; echo "$(cat "$d/state") $(cat "$d/draft") $(cat "$d/base") $(o rev-parse "$r") $r $(cat "$d/merge")" ;;
  checks)
    [ -s "$d/checks" ] || { echo "no checks reported on the '$r' branch" >&2; exit 1; }
    cat "$d/checks"
    ! grep -E '^pending' "$d/checks" >/dev/null || exit 8 ;;
  update-branch)
    t="$(o merge-tree --write-tree "$r" main)" || exit 1
    [ ! -e "$d/cuela" ] || t="$(o rev-parse "$r^{tree}")"
    c="$(o commit-tree "$t" -p "$r" -p main -m aldia)"
    o update-ref "refs/heads/$r" "$c"; o update-ref "refs/pull/$n/head" "$c"
    echo CLEAN > "$d/merge"; touch "$FAKE/caido"
    if [ -e "$d/semueve" ]; then
      o update-ref refs/heads/main "$(o commit-tree main^{tree} -p main -m otro)"; echo BEHIND > "$d/merge"
    fi
    [ ! -e "$d/cisinarrancar" ] || : > "$d/checks" ;;
  merge)
    [ "$4 $5" = "--merge --match-head-commit" ] && [ "$6" = "$(o rev-parse "$r")" ] || { echo "sha" >&2; exit 1; }
    [ ! -e "$d/falla" ] || { echo "GraphQL: no" >&2; exit 1; }
    t="$(o merge-tree --write-tree main "$r")" || exit 1
    o update-ref refs/heads/main "$(o commit-tree "$t" -p main -p "$r" -m "Merge #$n")"
    echo MERGED > "$d/state"
    [ ! -e "$d/corta" ] || mv "$ORIGIN" "$ORIGIN.x"
    [ ! -e "$FAKE/estricto" ] || for x in "$FAKE"/[0-9]*; do [ "$x" = "$d" ] || [ -e "$FAKE/desfase" ] || echo BEHIND > "$x/merge"; done ;;
esac
GH
chmod +x "$TMP/bin/gh"
export PATH="$TMP/bin:$PATH"

pr() { # pr <n> <rama> <fichero> <contenido>
  G checkout -q -b "$2" origin/main; echo "$4" > "$3"; G add "$3"; G commit -qm "$2"
  G push -q origin "$2" "$2:refs/pull/$1/head"; G checkout -q --detach origin/main
  mkdir -p "$FAKE/$1"
  echo OPEN > "$FAKE/$1/state"; echo false > "$FAKE/$1/draft"; echo main > "$FAKE/$1/base"
  echo "$2" > "$FAKE/$1/rama"; echo CLEAN > "$FAKE/$1/merge"; echo "pass test" > "$FAKE/$1/checks"
}
N=0
# nuevo: cwd en un clon con dos PR (1 toca a, 2 toca b) que encajan.
nuevo() {
  N=$((N+1)); local r="$TMP/r$N"
  export FAKE="$r/fake" ORIGIN="$r/origin.git"
  mkdir -p "$FAKE"; git init -q --bare -b main "$ORIGIN"
  git clone -q "$ORIGIN" "$r/repo" 2>/dev/null; cd "$r/repo" || exit 1
  G checkout -q -b main; echo 0 > a; echo 0 > b; echo 0 > c; G add a b c; G commit -qm init; G push -q origin main
  pr 1 ra a 1; pr 2 rb b 1
}
corre() { OUT="$("$TANDA" "$@" 2>&1)"; RC=$?; }
espera() { # espera <nombre> <rc> <fragmento>
  if [ "$RC" -ne "$2" ]; then fail "$1" "rc=$RC esperado $2: $OUT"; return; fi
  case "$OUT" in *"$3"*) pass "$1" ;; *) fail "$1" "falta [$3] en: $OUT" ;; esac
}
estado() { # estado <nombre> <PR mergeados esperados>
  local m="" x
  for x in "$FAKE"/[0-9]*; do [ "$(cat "$x/state")" != MERGED ] || m="$m$(basename "$x")"; done
  if [ "$m" = "$2" ]; then pass "$1"; else fail "$1" "mergeados [$m], esperaba [$2]"; fi
}
# orden: los argumentos de merge que imprime check.
orden() { corre check "$@"; read -r -a M <<< "$(printf '%s\n' "$OUT" | sed -n 's/^mergear: *tanda //p')"; }

nuevo; corre check 1 2
espera "check: dos PR listos proponen el merge" 0 "mergear:   tanda merge --base "
estado "check no mergea" ""
case "$OUT" in *hint:*) fail "calla las pistas de gh" "$OUT" ;; *) pass "calla las pistas de gh" ;; esac
orden 1 2; corre "${M[@]}"
espera "merge: la orden que imprime check funciona tal cual" 0 "es el árbol comprobado"
estado "merge: entran los dos" 12

nuevo; echo "fail lint" >> "$FAKE/2/checks"; corre check 1 2
espera "check: CI roja con el nombre del job" 1 "CI roja (lint)"
nuevo; echo "pending e2e" >> "$FAKE/2/checks"; corre check 1 2
espera "check: CI pendiente no está lista" 1 "CI pendiente"
nuevo; : > "$FAKE/2/checks"; corre check 1 2
espera "check: sin checks no es verde" 1 "no tiene ningún check"
orden --sin-ci 2 1 2; corre "${M[@]}"
espera "--sin-ci: check lo acepta y la orden de merge lo arrastra" 0 "es el árbol comprobado"
nuevo; : > "$FAKE/1/checks"; : > "$FAKE/2/checks"; corre check --sin-ci 2 1 2
espera "--sin-ci vale solo para su PR" 1 "NO 1"
nuevo; echo BLOCKED > "$FAKE/1/merge"; corre check 1
espera "check: bloqueado con CI verde dice qué puede faltar" 1 "falta una aprobación"
nuevo; orden 1; echo BLOCKED > "$FAKE/1/merge"; corre "${M[@]}"
espera "merge: bloqueado con CI verde no agota el plazo" 1 "falta una aprobación"
nuevo; echo false > "$FAKE/admite"; corre check 1
espera "repo sin merge commits: lo dice antes" 2 "no admite merge commits"
nuevo; G checkout -q -b rd ra; echo 7 > c; G commit -qam rd; G push -q origin rd rd:refs/pull/4/head; cp -r "$FAKE/1" "$FAKE/4"; echo rd > "$FAKE/4/rama"
G checkout -q --detach origin/main; corre check 4 1
espera "check: PR contenido en uno anterior" 1 "ya está dentro"
corre check 1 4; espera "check: apilados en su orden" 0 "OK 4"
nuevo; echo ra > "$FAKE/2/base"; corre check 1 2
espera "check: PR apilado dice cómo redirigirlo" 1 "gh pr edit 2 --base main"
nuevo; echo true > "$FAKE/1/draft"; corre check 1
espera "check: borrador" 1 "es borrador"
nuevo; pr 3 rc a 9; corre check 1 3
espera "check: conflicto entre PR abiertos nombra el fichero" 1 "conflicto en a"
corre check 3
espera "check: ese mismo PR solo, sin conflicto" 0 "OK 3"

nuevo; git worktree add -q "$TMP/w$N" ra; echo x > "$TMP/w$N/nuevo"; corre check 1
espera "check: ficheros sin commitear en el worktree de la hija avisan" 0 "aviso 1: 1 ficheros sin commitear"
G -C "$TMP/w$N" add nuevo; G -C "$TMP/w$N" commit -qm x; corre check 1
espera "check: commits sin subir en el worktree de la hija" 1 "1 commits sin subir"
nuevo; git worktree add -q --detach "$TMP/d$N" ra; echo x > "$TMP/d$N/a"; G -C "$TMP/d$N" commit -qam x; corre check 1
espera "check: commits sin subir en un worktree en detached HEAD" 1 "1 commits sin subir"
nuevo; G checkout -q ra; echo x > c; G commit -qam x; G checkout -q --detach origin/main; corre check 1
espera "check: rama local adelantada sin worktree" 1 "sin subir en la rama local ra"

nuevo; corre check 1 2; git worktree add -q --detach "$TMP/c$N" "$(printf '%s\n' "$OUT" | sed -n 's/^combinado: //p')"
corre check 1 2; espera "check: el worktree del combinado no cuenta como trabajo sin subir" 0 "mergear:"

nuevo; orden 1 2; G checkout -q rb; echo 2 > b; G commit -qam mas; G push -q origin rb rb:refs/pull/2/head; corre "${M[@]}"
espera "merge: para si un PR cambió desde check" 1 "se verificó"
estado "merge: lo anterior al fallo queda mergeado y lo dice" 1
case "$OUT" in *"mergeados: 1"*) pass "merge: el informe nombra lo mergeado" ;; *) fail "informe" "$OUT" ;; esac

nuevo; orden 1 2; G checkout -q main; echo 5 > c; G commit -qam c; G push -q origin main; corre "${M[@]}"
espera "merge: para si la principal se movió" 1 "se ha movido"
estado "merge: principal movida, no entra nada" ""

nuevo; orden 1 2; touch "$FAKE/1/falla"; corre "${M[@]}"
espera "merge: gh pr merge que falla para la tanda" 1 "gh pr merge falló"
estado "merge: tras el fallo no sigue con el resto" ""
nuevo; orden 1 2; echo "fail lint" > "$FAKE/1/checks"; corre "${M[@]}"
espera "merge: CI que se puso roja tras check" 1 "CI roja (lint)"
nuevo; orden 1; echo "pending e2e" > "$FAKE/1/checks"; TANDA_MAX=0 corre "${M[@]}"
espera "merge: la espera tiene tope" 1 "sin estar listo"
estado "merge: con la CI pendiente no mergea" ""

nuevo; touch "$FAKE/estricto"; orden 1 2; corre "${M[@]}"
espera "merge: rama al día obligatoria, actualiza y mergea" 0 "es el árbol comprobado"
estado "merge: con rama al día entran los dos" 12
nuevo; touch "$FAKE/estricto" "$FAKE/2/cuela"; orden 1 2; corre "${M[@]}"
espera "merge: un commit de actualización que no es solo el merge, para" 1 "no es solo el merge"
estado "merge: ese PR no entra" 1
nuevo; touch "$FAKE/estricto" "$FAKE/2/semueve"; orden 1 2; corre "${M[@]}"
espera "merge: la principal se mueve mientras espera, lo dice" 1 "PARA en 2: main se ha movido"
nuevo; touch "$FAKE/estricto" "$FAKE/desfase"; orden 1 2; corre "${M[@]}"
espera "merge: estricta y GitHub aún dice CLEAN, la pone al día igual" 0 "2: pide la rama al día"
nuevo; touch "$FAKE/estricto" "$FAKE/2/cisinarrancar"; orden 1 2; TANDA_MAX=1 corre "${M[@]}"
espera "merge: tras ponerla al día no mergea sin checks" 1 "CI ninguna"
estado "merge: sin checks tras actualizar, no entra" 1
nuevo; touch "$FAKE/estricto"; orden 1 2; printf 'x\nx\n' > "$FAKE/caidas"; corre "${M[@]}"
espera "merge: aguanta un fallo pasajero de gh" 0 "es el árbol comprobado"
nuevo; orden 1 2; touch "$FAKE/1/corta"; corre "${M[@]}"
espera "merge: sin red tras mergear, dice qué pudo entrar" 1 "PARA en 1: mergeado según gh"

nuevo; corre; espera "sin orden: uso" 2 "uso:"
corre check x; espera "check: número no válido" 2 "no es un número de PR"
corre merge 1:abc; espera "merge: sha corto" 2 "sha de 40"
corre merge "1:$(git rev-parse ra)"; espera "merge: sin --base ni --arbol" 2 "la imprime tanda check"
corre check 99; espera "check: PR que no existe" 2 "gh no lee el PR 99"

printf '%d pasan, %d fallan\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
