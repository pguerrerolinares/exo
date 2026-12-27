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

tiene "sin capturas lo dice" '- Ninguna.'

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

# Capturas de referencia: el PNG es binario y en el diff de texto no se ve.
S=android/app/src/test/screenshots
( cd "$T/r" && mkdir -p "$S" docs && printf 'a\0' > "$S/cambia.png" && printf 'b\0' > "$S/borra.png" )
c capturas-base
( cd "$T/r" && printf 'c\0' > "$S/cambia.png" && rm "$S/borra.png" && printf 'd\0' > "$S/año nuevo.png" && printf 'e\0' > docs/otra.png )
c capturas
"$X" "$T/r" HEAD~1 HEAD > "$T/out"
tiene "captura cambiada" "- \`$S/cambia.png\` (cambiada)"
tiene "captura borrada" "- \`$S/borra.png\` (borrada)"
tiene "captura nueva, no ASCII y con espacios" "- \`$S/año nuevo.png\` (nueva)"
no_tiene "un PNG fuera de los tests no sale" 'docs/otra.png'

# Kotlin: el nombre del test no lleva prefijo y puede ir entre backticks.
K=app/src/test/java/T.kt
( cd "$T/r" && mkdir -p "$(dirname "$K")" app/src/main && printf '@Test\nfun borrado() { // fun fact\n@Test\nfun viejo() {\n@Test\nfun `con espacios y ñ`() {\n@Test\nfun sigue() {\n@Test\nfun comentado() {\n@Test\nfun apagado() {\nprivate fun ayuda() {\nfun ayuda2(x: Int) {\n' > "$K" && printf 'fun produccion() {\n' > app/src/main/M.kt && printf '@Test\nfun uno() {\n}\nval x = 1\n' > "${K%T.kt}U.kt" )
c kotlin-base
( cd "$T/r" && printf '@Test\nfun nuevo() {\n@org.junit.Ignore("luego")\n@Test\nfun sigue() {\n// fun comentado() {\nfun apagado() {\n@Suppress("X")\nval a = 1\n' > "$K" && : > app/src/main/M.kt && printf 'fun uno() {\n}\nval x = 1\n@Test\nfun dos() {\n' > "${K%T.kt}U.kt" )
c kotlin
"$X" "$T/r" HEAD~1 HEAD > "$T/out"
for v in borrado viejo comentado 'con espacios y ñ'; do tiene "test de Kotlin quitado: $v" "- \`$v\`"; done
tiene "quitar solo el @Test se ve" "- \`$K: 4 @Test quitados y 0 añadidos\`"
tiene "un test nuevo no tapa al apagado" "- \`${K%T.kt}U.kt: 1 @Test quitados y 1 añadidos\`"
for v in sigue ayuda ayuda2 produccion; do no_tiene "no es un test de Kotlin quitado: $v" "- \`$v\`"; done
tiene "@Ignore" '`@org.junit.Ignore("luego")`'; tiene "@Suppress" '`@Suppress("X")`'

echo "test-factory-supresiones: $pass pass, $fail fail"
[ "$fail" -eq 0 ]
