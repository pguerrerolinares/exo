#!/usr/bin/env bash
# Test de factory-supresiones.sh sobre un repo de juguete. Lo caro aquí es el
# silencio: una supresión que el script no ve sale en el PR como «ninguna».
# shellcheck disable=SC2016 # los backticks son markdown literal que se espera en la salida
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
X="$PWD/scripts/factory-supresiones.sh"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
pass=0 fail=0
ok() { if [ "$2" = "$3" ]; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: esperaba «$3», salió «$2»"; fi; }
tiene() { if grep -qF -- "$2" "$T/out"; then pass=$((pass+1)); else fail=$((fail+1)); echo "[FAIL] $1: falta «$2» en:"; cat "$T/out"; fi; }
no_tiene() { if grep -qF -- "$2" "$T/out"; then fail=$((fail+1)); echo "[FAIL] $1: sobra «$2» en:"; cat "$T/out"; else pass=$((pass+1)); fi; }
c() { git -C "$T/r" add -A && git -C "$T/r" -c user.name=t -c user.email=t@t.invalid commit -qm "$1"; }

git init -q "$T/r"; cd "$T/r" || exit 1
echo x > "con espacios.py"; echo x > año.py; echo x > c.ts; echo x > README.md; echo x > largo.py
printf 'def test_z():\n  pass\ndef test_fuera():\n  pass\n' > t.py
printf '#[test]\nfn suma_bien() {}\n#[tokio::test]\nasync fn sigue() {}\n' > l.rs
printf 'it("uno", f)\nit("dos", f)\na.split(",")\nemit("done")\n' > j.js
c base
printf 'x  # noqa\n' > "con espacios.py"; printf 'x\ny  # type: ignore\n' > año.py
printf '++ i;  // @ts-ignore\nz as any\nxit("a", f)\nit.concurrent.skip("b", f)\ntest.fixme("c", f)\n' > c.ts
echo 'usa `# noqa` con cuidado' > README.md
printf 'x = "%s"  # noqa: E501\n' "$(printf 'a%.0s' $(seq 200))" > largo.py
printf 'from pytest import mark\n@mark.skip\ndef test_z():\n  pass\n' > t.py
printf '#![allow(dead_code)]\n#[tokio::test]\nasync fn sigue() {}\n' > l.rs
printf 'it.skip("uno", f)\nb.split(";")\n' > j.js
printf 'func TestA(t *testing.T) { t.SkipNow() }\n' > g.go
printf 'echo hola # shellcheck disable=SC2086\n' > s.sh
c cambio
for i in $(seq 60); do echo "v$i = 1  # noqa" >> muchos.py; done; c muchos
cd "$T" || exit 1

"$X" "$T/r" HEAD~2 HEAD~1 > "$T/out"; ok "sale 0 con hallazgos" "$?" 0
tiene "nombre con espacios, sin tabulador" '`con espacios.py:1` `x  # noqa`'
tiene "nombre no ASCII, sin escapes" '`año.py:2` `y  # type: ignore`'
tiene "una línea que empieza por ++ no es cabecera" '`c.ts:1` `++ i;  // @ts-ignore`'
tiene "as any" '`c.ts:2`'
tiene "xit" '`c.ts:3`'
tiene "skip encadenado" '`c.ts:4`'
tiene "fixme" '`c.ts:5`'
tiene "marca al final de una línea larga" '# noqa: E501`'
tiene "mark.skip importado" '`t.py:2` `@mark.skip`'
tiene "allow de crate" '`l.rs:1`'
tiene "it.skip" '`j.js:1`'
tiene "SkipNow" '`g.go:1`'
tiene "shellcheck disable" '`s.sh:1`'
no_tiene "la prosa no suprime" 'README.md'
tiene "test de Python quitado" '- `test_fuera`'
tiene "test de Rust quitado, sin prefijo" '- `suma_bien`'
tiene "test de JS quitado" '- `dos`'
no_tiene "el test de Rust que sigue no sale" '- `sigue`'
no_tiene "it.skip no es un test quitado" '- `uno`'
no_tiene "split no es un test" '- `,`'
no_tiene "emit no es un test" '- `done`'

"$X" "$T/r" HEAD~1 HEAD > "$T/out"
ok "tope de entradas" "$(grep -c 'muchos.py' "$T/out")" 40
tiene "dice cuántas faltan" '… y 20 más'

git -C "$T/r" config color.ui always
"$X" "$T/r" HEAD~2 HEAD~1 > "$T/out"
tiene "color.ui=always no lo ciega" '`año.py:2`'
git -C "$T/r" config --unset color.ui

"$X" "$T/r" HEAD HEAD > "$T/out"; ok "sale 0 sin cambios" "$?" 0
tiene "sin cambios dice ninguna" 'Supresiones nuevas: ninguna.'
tiene "sin cambios dice ninguno" 'Tests quitados: ninguno.'
"$X" "$T/r" noexiste HEAD > "$T/out" 2>/dev/null; ok "base inexistente sale 2" "$?" 2
"$X" "$T/r" > "$T/out" 2>/dev/null; ok "sin argumentos sale 2" "$?" 2

echo "test-factory-supresiones: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
