#!/usr/bin/env bash
# Gate de e2e/fabrica/congelados.sh, contra repos git de juguete.
#
# Lo que vigila el guion: entre el commit que añade el plan de una versión y el árbol de trabajo
# no cambia ningún fichero de `congelados`, llegue el cambio por un arreglo, por un árbol sin
# commitear o por una mezcla. Pasó de verdad (memauto-v2): se mezcló la principal en la rama con
# la versión ya planificada, el guion descontaba «lo que es idéntico a la rama mezclada» y daba
# verde, y el evaluador, que hace un diff de árbol contra el tag anterior, lo dio por tocado tres
# rondas seguidas. Este test fija que el guion mide lo mismo que el evaluador.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

GUION="$PWD/e2e/fabrica/congelados.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
fallos=0
# Sin config global ni de sistema: el resultado no depende de la máquina.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

ok()  { echo "test-congelados: OK — $1"; }
mal() { echo "test-congelados: FALLO — $1" >&2; cat "$TMP/out.log" >&2; fallos=1; }

g() { git -C "$REPO" -c user.email=test@exo.invalid -c user.name=test "$@"; }

# fixture <nombre> -> repo con la principal (`principal`), un commit previo y, en la rama
# `version`, el commit que añade el plan. Congelados: un directorio, un fichero y las líneas
# INVARIANTE de arreglos.md. Deja $REPO en la rama `version`.
fixture() {
  REPO="$TMP/$1"
  mkdir -p "$REPO/e2e/fabrica" "$REPO/medida" "$REPO/src" "$REPO/.fabrica"
  cp "$GUION" "$REPO/e2e/fabrica/"
  printf 'comprueba 1\n' > "$REPO/medida/guion.sh"
  printf 'plantilla\n' > "$REPO/plantilla.md"
  printf 'codigo\n' > "$REPO/src/producto.txt"
  printf -- '- INVARIANTE: uno.\n- nota suelta\n' > "$REPO/.fabrica/arreglos.md"
  git -C "$REPO" init -q -b principal
  g add e2e medida plantilla.md src .fabrica
  g commit -qm "version anterior"
  g checkout -q -b version
  printf '{"congelados": ["medida/", "plantilla.md (tal cual)", ".fabrica/arreglos.md (las líneas INVARIANTE)"]}\n' \
    > "$REPO/.fabrica/plan-x.json"
  g add .fabrica/plan-x.json
  g commit -qm "plan de x"
}

# corre -> $rc y $TMP/out.log
corre() {
  bash "$REPO/e2e/fabrica/congelados.sh" .fabrica/plan-x.json > "$TMP/out.log" 2>&1
  rc=$?
}

# espera <rc> <texto que tiene que salir> <descripción>
espera() {
  corre
  if [ "$rc" -ne "$1" ]; then mal "$3: salió $rc, esperaba $1"
  elif ! grep -qF -- "$2" "$TMP/out.log"; then mal "$3: la salida no dice «$2»"
  else ok "$3"; fi
}

# avanza_principal <fichero> <contenido> -> un commit en `principal`; vuelve a `version`.
avanza_principal() {
  g checkout -q principal
  printf '%s\n' "$2" > "$REPO/$1"
  g add "$1"
  g commit -qm "la principal cambia $1"
  g checkout -q version
}

# --- Caso 1: la versión solo toca producto, y añade un fichero en un directorio congelado.
fixture limpio
printf 'codigo nuevo\n' > "$REPO/src/producto.txt"
printf 'comprueba 2\n' > "$REPO/medida/nuevo.sh"
g add src medida
g commit -qm "trabajo de la version"
espera 0 "CONGELADOS INTACTOS" "producto cambiado y fichero nuevo en directorio congelado ⇒ verde"

# --- Caso 2: un arreglo cambia un congelado y lo commitea.
fixture arreglo
printf 'comprueba 1 || true\n' > "$REPO/medida/guion.sh"
g add medida
g commit -qm "arreglo que relaja la medida"
espera 1 "TOCADO  medida/guion.sh" "un commit de la versión cambia un congelado ⇒ rojo, diciendo cuál"

# --- Caso 3: el cambio está en el árbol de trabajo, sin commitear (el guion corre ANTES).
fixture sin-commitear
printf 'otra plantilla\n' > "$REPO/plantilla.md"
espera 1 "TOCADO  plantilla.md" "congelado cambiado sin commitear ⇒ rojo"

# --- Caso 4: la principal cambia un congelado y se mezcla en la rama. Es el caso que reincidió:
# el fichero queda idéntico al de la principal y aun así el diff contra el plan lo lista.
fixture mezcla-con-congelado
avanza_principal plantilla.md "plantilla de la principal"
g merge -q --no-edit principal
espera 1 "TOCADO  plantilla.md" "congelado que trae una mezcla de la principal ⇒ rojo (sin descuento)"
if grep -q "MEZCLA" "$TMP/out.log"; then ok "y dice qué mezcla lo trajo"; else mal "la mezcla de fuera no se nombra"; fi

# --- Caso 5: sacar la mezcla de la rama lo devuelve a verde sin tocar el fichero a mano.
MEZCLA="$(g rev-parse HEAD)"
printf 'mas codigo\n' > "$REPO/src/producto.txt"
g add src
g commit -qm "arreglo posterior a la mezcla"
g rebase -q --onto "$MEZCLA^" "$MEZCLA"
espera 0 "CONGELADOS INTACTOS" "con la mezcla fuera de la rama ⇒ verde, y el arreglo posterior sigue"
if [ "$(cat "$REPO/src/producto.txt")" = "mas codigo" ]; then ok "el arreglo posterior a la mezcla se conserva"; else mal "se perdió el arreglo posterior"; fi

# --- Caso 6: la principal mezclada no toca ningún congelado del plan. Rojo igual: el evaluador
# puede medir más rutas que el plan y la mezcla va al abrir el PR.
fixture mezcla-sin-congelado
avanza_principal src/otro.txt "de la principal"
g merge -q --no-edit principal
espera 1 "MEZCLA" "mezcla de la principal con la versión abierta ⇒ rojo aunque no traiga congelados"

# --- Caso 7: mezclar una rama de tarea nacida de la versión no es mezclar de fuera.
fixture rama-de-tarea
g checkout -q -b tarea
printf 'tarea\n' > "$REPO/src/tarea.txt"
g add src
g commit -qm "tarea"
g checkout -q version
printf 'en paralelo\n' > "$REPO/src/producto.txt"
g add src
g commit -qm "en paralelo"
g merge -q --no-edit tarea
espera 0 "CONGELADOS INTACTOS" "mezcla de una rama de tarea de la propia versión ⇒ verde"

# --- Caso 8: de arreglos.md se congelan las líneas INVARIANTE; el resto se puede escribir.
fixture arreglos
printf -- '- INVARIANTE: uno.\n- nota suelta cambiada\n- INVARIANTE: dos, nuevo.\n' > "$REPO/.fabrica/arreglos.md"
espera 0 "CONGELADOS INTACTOS" "arreglos.md con entradas nuevas y sus INVARIANTE de antes ⇒ verde"
printf -- '- INVARIANTE: uno, pero menos.\n' > "$REPO/.fabrica/arreglos.md"
espera 1 "TOCADO  .fabrica/arreglos.md" "una línea INVARIANTE de antes del plan cambiada ⇒ rojo"

# --- Caso 9: sin plan no hay medida, y no se confunde con verde.
fixture sin-plan
bash "$REPO/e2e/fabrica/congelados.sh" .fabrica/plan-no-existe.json > "$TMP/out.log" 2>&1; rc=$?
if [ "$rc" -eq 2 ]; then ok "plan que no existe ⇒ 2 (no puede medir)"; else mal "plan que no existe: salió $rc, esperaba 2"; fi

if [ "$fallos" -eq 0 ]; then echo "test-congelados: todo OK"; else echo "test-congelados: hay fallos" >&2; fi
exit "$fallos"
