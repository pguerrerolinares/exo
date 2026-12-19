#!/usr/bin/env bash
# Test standalone para compose-inject.sh (componedor A1, spec transporte §5.1).
# Perfiles por agent_type, tope 3KB, canario por fichero de ventana.
# Fixtures en mktemp -d; nunca toca la KB real ni ~/.exo/state/reflex-inject-canary.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
COMPOSE="${SCRIPT_DIR}/compose-inject.sh"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Aislamiento global (F3.1): el cap final ahora loguea via _reflex-log.sh
# (default $HOME/.exo/state/reflex-log.jsonl) cuando de verdad trunca. Ningún
# caso existente lo dispara hoy, pero fijar esto evita que un fixture futuro
# ensucie el log real por accidente.
export REFLEX_LOG_FILE="$TMP/reflex-log.jsonl"

PASS=0
FAIL=0

pass() { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s — %s\n' "$1" "$2"; FAIL=$((FAIL+1)); }

contains()     { case "$1" in *"$2"*) return 0 ;; *) return 1 ;; esac; }
not_contains() { case "$1" in *"$2"*) return 1 ;; *) return 0 ;; esac; }

# --- validador de UTF-8 sin iconv ---
# Devuelve 0 si el fichero es UTF-8 valido, !=0 si tiene bytes invalidos.
#
# Esto era "iconv -f utf8 -t utf8 fichero", y en Windows era una asercion VACUA:
# en este Git Bash iconv solo existe como DLL, no como ejecutable, asi que el
# shell devolvia 127, el "|| UTF8_OK=0" se disparaba y el caso 9 daba FAIL sin
# haber mirado un solo byte del fichero. Falso negativo puro: el producto
# (compose-inject.sh) corta por lineas enteras y por construccion no puede
# partir un caracter multibyte. Lo que fallaba era el instrumento, no la pieza.
#
# El truco de grep: en un locale UTF-8, GNU grep no considera que una linea con
# una secuencia multibyte invalida "coincida" ni siquiera con '.*'. Por tanto
# -v '.*' (lineas que NO coinciden) selecciona exactamente las lineas con bytes
# invalidos, y basta con que haya una. -a trata el fichero como texto aunque
# lleve NUL, -x ancla la comparacion a la linea entera, -q corta al primer
# hallazgo.
#
# LC_ALL=C.UTF-8 es obligatorio, no cosmetico: bajo LC_ALL=C todo byte es un
# caracter valido, grep deja de discriminar y volveriamos justo a la asercion
# vacua que estamos quitando (comprobado en esta maquina: con LC_ALL=C la
# fixture sana y la rota dan las dos el mismo rc). Y ese es el motivo de que el
# caso 0 de mas abajo sea un self-test negativo: si en alguna maquina este
# validador dejara de distinguir un fichero roto de uno sano, la suite se pone
# roja de forma visible en vez de aprobar por no estar midiendo nada.
es_utf8_valido() { ! LC_ALL=C.UTF-8 grep -qaxv '.*' "$1"; }

# =========================================================================
# Caso 0 (self-test del arnes): el validador UTF-8 tiene que DISTINGUIR.
# No prueba compose-inject.sh, prueba el instrumento con el que el caso 9 lo
# juzga. Un validador que diga "valido" a todo pasaria el caso 9 siempre y no
# nos enteraramos nunca — que es exactamente lo que llevaba pasando al reves
# con iconv. Las fixtures se escriben con escapes \xNN a proposito, para que la
# prueba dependa de bytes concretos y no de con que codificacion se haya
# guardado este propio fichero.
# =========================================================================
{
  UTF8_FIX_OK="$TMP/utf8_sano.txt"
  UTF8_FIX_ROTO="$TMP/utf8_roto.txt"
  # Sano: acentos, ñ y € (2 y 3 bytes), y una ultima linea sin salto final,
  # que es la forma que tiene la salida real cuando el cap recorta.
  printf 'l\xc3\xadnea con acentos: \xc3\xa1rbol, \xc3\xb1, \xe2\x82\xac\nsin salto final: \xc3\xbc' > "$UTF8_FIX_OK"
  # Roto: \xc3 abre una secuencia de 2 bytes y le sigue '(' (0x28), que no es
  # un byte de continuacion valido (0x80-0xBF). Es el destrozo exacto que
  # produciria un corte a mitad de caracter multibyte, o sea lo unico que el
  # caso 9 pretende descartar.
  printf 'roto aqui: \xc3\x28 fin\n' > "$UTF8_FIX_ROTO"
  es_utf8_valido "$UTF8_FIX_OK";   RC_SANO=$?
  es_utf8_valido "$UTF8_FIX_ROTO"; RC_ROTO=$?
  if [ "$RC_SANO" -eq 0 ] && [ "$RC_ROTO" -ne 0 ]; then
    pass "caso0: el validador UTF-8 acepta la fixture sana y RECHAZA la rota (no es vacuo)"
  else
    fail "caso0: el validador UTF-8 acepta la fixture sana y RECHAZA la rota (no es vacuo)" \
      "rc_sano=$RC_SANO (esperado 0) rc_roto=$RC_ROTO (esperado !=0)"
  fi
}

# --- fixture básica: executor.md + KB (core-index con Doctrina compacta / Cores, otra-nota, proj) ---
EXEC_MD="$TMP/executor_basico.md"
cat > "$EXEC_MD" <<'EOF'
---
name: executor
description: fixture de prueba
model: sonnet
---

FRAGMENTO_DOCTRINA_TEST cuerpo de doctrina de prueba para compose-inject.
Segunda línea de doctrina fixture, para verificar que se extrae del cuerpo
(tras el segundo delimitador de frontmatter) y no del frontmatter mismo.
EOF

KB1="$TMP/kb1"
mkdir -p "$KB1/core" "$KB1/projects"
cat > "$KB1/core/core-index.md" <<'EOF'
# Core Index (fixture)

## Doctrina compacta
- ORQUESTADOR: bullet uno de doctrina compacta fixture.
- COST PYRAMID: bullet dos de doctrina compacta fixture.
- Bullet tres de relleno fixture.

## Cores
- core-a: nota core A fixture.
- core-b: nota core B fixture.
EOF
cat > "$KB1/core/otra-nota.md" <<'EOF'
# Título Otra Nota
Contenido de relleno para la fixture.
EOF
cat > "$KB1/projects/proj.md" <<'EOF'
# Título Proyecto Fixture
Contenido de proyecto fixture.
EOF

NO_CANARY="$TMP/no-existe-canario"

# =========================================================================
# Caso 1: --type general-purpose con KB fixture ⇒ header + doctrina +
# doctrina compacta + ≥1 ruta real.
# =========================================================================
{
  OUT1="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose --kb "$KB1")"
  EC1=$?
  if [ $EC1 -eq 0 ] \
     && contains "$OUT1" "=== Contexto inyectado" \
     && contains "$OUT1" "FRAGMENTO_DOCTRINA_TEST" \
     && contains "$OUT1" "ORQUESTADOR" \
     && contains "$OUT1" "$KB1/core/otra-nota.md"; then
    pass "caso1: general-purpose ⇒ header+doctrina+compacta+ruta"
  else
    fail "caso1: general-purpose ⇒ header+doctrina+compacta+ruta" "ec=$EC1 out=$OUT1"
  fi
}

# =========================================================================
# Caso 2: --type exo:executor (perfil reducido) ⇒ SIN doctrina, SIN
# ORQUESTADOR/COST PYRAMID (sin doctrina compacta), CON ≥1 ruta.
# =========================================================================
{
  OUT2="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type exo:executor --kb "$KB1")"
  EC2=$?
  if [ $EC2 -eq 0 ] \
     && not_contains "$OUT2" "FRAGMENTO_DOCTRINA_TEST" \
     && not_contains "$OUT2" "ORQUESTADOR" \
     && not_contains "$OUT2" "COST PYRAMID" \
     && contains "$OUT2" "$KB1/core/otra-nota.md"; then
    pass "caso2: exo:executor (reducido) ⇒ sin doctrina/compacta, con ruta"
  else
    fail "caso2: exo:executor (reducido) ⇒ sin doctrina/compacta, con ruta" "ec=$EC2 out=$OUT2"
  fi
}

# =========================================================================
# Caso 3: --type Explore (perfil divergente) ⇒ doctrina + rutas con línea
# de índice (título), SIN bloque "Doctrina compacta".
# =========================================================================
{
  OUT3="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type Explore --kb "$KB1")"
  EC3=$?
  if [ $EC3 -eq 0 ] \
     && contains "$OUT3" "FRAGMENTO_DOCTRINA_TEST" \
     && contains "$OUT3" "$KB1/core/otra-nota.md" \
     && contains "$OUT3" "Título Otra Nota" \
     && not_contains "$OUT3" "Doctrina compacta"; then
    pass "caso3: Explore (divergente) ⇒ doctrina+rutas con título, sin compacta"
  else
    fail "caso3: Explore (divergente) ⇒ doctrina+rutas con título, sin compacta" "ec=$EC3 out=$OUT3"
  fi
}

# =========================================================================
# Caso 4: --type tipo-inventado-xyz (perfil _default=doctrina) ⇒ solo
# doctrina, ≤1100 bytes.
# =========================================================================
{
  OUT4_FILE="$TMP/out4.txt"
  REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type tipo-inventado-xyz --kb "$KB1" > "$OUT4_FILE"
  EC4=$?
  OUT4="$(cat "$OUT4_FILE")"
  BYTES4="$(wc -c < "$OUT4_FILE" | tr -d ' ')"
  if [ $EC4 -eq 0 ] \
     && contains "$OUT4" "FRAGMENTO_DOCTRINA_TEST" \
     && not_contains "$OUT4" "Notas canonicas" \
     && [ "$BYTES4" -le 1100 ]; then
    pass "caso4: tipo-inventado-xyz (_default=doctrina) ⇒ solo doctrina, ≤1100B"
  else
    fail "caso4: tipo-inventado-xyz (_default=doctrina) ⇒ solo doctrina, ≤1100B" \
      "ec=$EC4 bytes=$BYTES4 out=$OUT4"
  fi
}

# =========================================================================
# Fixture REALISTA para casos 5-6: executor.md ~1192B de cuerpo, core-index
# con "Doctrina compacta" ≥1KB, 6 rutas largas en projects/.
# =========================================================================
gen_body() {  # gen_body <bytes> — repite una frase ASCII hasta cubrir <bytes>
  local n="$1" phrase body
  phrase="Doctrina de prueba realista para compose-inject: verifica el cap de bytes del perfil ejecucion en escenarios de tamaño real. "
  body=""
  while [ "${#body}" -lt "$n" ]; do
    body="${body}${phrase}"
  done
  printf '%s' "$body" | head -c "$n"
}

EXEC_REAL="$TMP/executor_realista.md"
{
  printf -- '---\nname: executor\ndescription: fixture realista\nmodel: sonnet\n---\n\n'
  gen_body 1192
} > "$EXEC_REAL"

KB5="$TMP/kb5"
mkdir -p "$KB5/core" "$KB5/projects"
{
  printf '# Core Index (fixture realista)\n\n## Doctrina compacta\n'
  gen_body 1100
  printf '\n\n## Cores\n- core-a: nota core A fixture realista.\n- core-b: nota core B fixture realista.\n'
} > "$KB5/core/core-index.md"

i=1
while [ "$i" -le 6 ]; do
  f="$KB5/projects/proyecto-con-nombre-muy-largo-para-simular-rutas-reales-de-produccion-numero-$i-en-el-fixture.md"
  printf '# Título Proyecto Largo %d\nContenido de relleno número %d para robustecer el tamaño del fixture realista de projects.\n' "$i" "$i" > "$f"
  i=$((i+1))
done

CANARY5="$TMP/canario5"
printf 'RFX-A1-K3P7\n' > "$CANARY5"

OUT5_FILE="$TMP/out5.txt"
REFLEX_EXECUTOR_MD="$EXEC_REAL" REFLEX_CANARY_FILE="$CANARY5" \
  "$COMPOSE" --type general-purpose --kb "$KB5" > "$OUT5_FILE"
EC5=$?
BYTES5="$(wc -c < "$OUT5_FILE" | tr -d ' ')"

# =========================================================================
# Caso 5: cap con fixture realista + canario ⇒ bloque total ≤2048 bytes.
# =========================================================================
{
  if [ $EC5 -eq 0 ] && [ "$BYTES5" -le 3072 ]; then
    pass "caso5: fixture realista + canario ⇒ total ≤3072B (bytes=$BYTES5)"
  else
    fail "caso5: fixture realista + canario ⇒ total ≤3072B" "ec=$EC5 bytes=$BYTES5"
  fi
}

# =========================================================================
# Caso 6: sobre el mismo bloque del caso 5, canario presente + ≥1 ruta;
# repetido sin REFLEX_CANARY_FILE ⇒ sin "token".
# =========================================================================
{
  OUT5="$(cat "$OUT5_FILE")"
  OUT6_FILE="$TMP/out6.txt"
  REFLEX_EXECUTOR_MD="$EXEC_REAL" REFLEX_CANARY_FILE="$TMP/no-existe-canario-caso6" \
    "$COMPOSE" --type general-purpose --kb "$KB5" > "$OUT6_FILE"
  EC6=$?
  OUT6="$(cat "$OUT6_FILE")"
  if contains "$OUT5" "incluye el token RFX-A1-K3P7" \
     && contains "$OUT5" "$KB5/projects/" \
     && [ $EC6 -eq 0 ] \
     && not_contains "$OUT6" "token"; then
    pass "caso6: canario presente+ruta en caso5; sin canary-file ⇒ sin 'token'"
  else
    fail "caso6: canario presente+ruta en caso5; sin canary-file ⇒ sin 'token'" \
      "ec6=$EC6 out5=$OUT5 out6=$OUT6"
  fi
}

# =========================================================================
# Caso 7: degradación --kb /ruta/inexistente ⇒ exit 0, solo doctrina, sin
# crash (sin digest de KB).
# =========================================================================
{
  OUT7="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose --kb "/ruta/inexistente-xyz-123")"
  EC7=$?
  if [ $EC7 -eq 0 ] \
     && contains "$OUT7" "FRAGMENTO_DOCTRINA_TEST" \
     && not_contains "$OUT7" "Notas canonicas" \
     && not_contains "$OUT7" "Doctrina compacta"; then
    pass "caso7: --kb inexistente ⇒ exit0, solo doctrina, sin crash"
  else
    fail "caso7: --kb inexistente ⇒ exit0, solo doctrina, sin crash" "ec=$EC7 out=$OUT7"
  fi
}

# =========================================================================
# Caso 8: --type ausente, o perfiles ilegibles ⇒ exit≠0 y stdout vacío.
# =========================================================================
{
  OUT8A="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --kb "$KB1" 2>/dev/null)"
  EC8A=$?
  OUT8B="$(REFLEX_INJECT_PROFILES="/dev/null" REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose --kb "$KB1" 2>/dev/null)"
  EC8B=$?
  if [ $EC8A -ne 0 ] && [ -z "$OUT8A" ] && [ $EC8B -ne 0 ] && [ -z "$OUT8B" ]; then
    pass "caso8: --type ausente / perfiles ilegibles ⇒ exit≠0, stdout vacío"
  else
    fail "caso8: --type ausente / perfiles ilegibles ⇒ exit≠0, stdout vacío" \
      "ec8a=$EC8A out8a=$OUT8A ec8b=$EC8B out8b=$OUT8B"
  fi
}

# =========================================================================
# Caso 9 (I4/M4): cortes por LÍNEAS, no a mitad de línea. Fixture construida a
# medida: 3 líneas cortas + 1 línea larga (04) diseñada para que el corte
# CRUDO a 800B (comportamiento VIEJO, head -c) caiga exactamente a mitad del
# carácter multibyte "í" (2 bytes UTF-8) de esa línea, y 16 líneas más detrás
# que nunca deberían sobrevivir al cap. Verifica: (a) cada línea del bloque
# emitido coincide LITERAL con una línea completa del fuente (ninguna quedó
# cortada a mitad); (b) menos de 20 líneas sobreviven (el cap sí actuó); (c)
# el bloque es UTF-8 válido de punta a punta (iconv -f utf8 -t utf8 no falla —
# un corte a mitad del "í" lo haría fallar, y es justo lo que el corte VIEJO
# produce en esta fixture).
# =========================================================================
EXEC_LINEAS="$TMP/executor_lineas.md"
printf -- '---\nname: executor\ndescription: fixture de lineas\nmodel: sonnet\n---\n\n' > "$EXEC_LINEAS"
i=1
while [ "$i" -le 3 ]; do
  printf 'LINEA_DOCTRINA_%02d: relleno corto de la fixture de lineas, item %02d.\n' "$i" "$i" >> "$EXEC_LINEAS"
  i=$((i+1))
done
CUM3="$(wc -c < "$EXEC_LINEAS" | tr -d ' ')"
PREFIX4="LINEA_DOCTRINA_04: "
PREFIX4_LEN="$(printf '%s' "$PREFIX4" | wc -c)"
# bytes ASCII de relleno tras el prefijo, hasta 1 byte ANTES del limite de 800B
PAD_LEN=$(( 800 - CUM3 - PREFIX4_LEN - 1 ))
PAD="$(printf 'x%.0s' $(seq 1 "$PAD_LEN"))"
printf '%s%sí resto de la linea larga numero 04 que sigue despues del caracter multibyte, con relleno adicional hasta superar con margen el presupuesto de 800 bytes de doctrina().\n' \
  "$PREFIX4" "$PAD" >> "$EXEC_LINEAS"
i=5
while [ "$i" -le 20 ]; do
  printf 'LINEA_DOCTRINA_%02d: relleno corto de la fixture de lineas, item %02d.\n' "$i" "$i" >> "$EXEC_LINEAS"
  i=$((i+1))
done
{
  OUT9_FILE="$TMP/out9.txt"
  REFLEX_EXECUTOR_MD="$EXEC_LINEAS" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type tipo-inventado-para-truncar --kb "$KB1" > "$OUT9_FILE"
  EC9=$?
  N_LINEAS_SALIDA="$(grep -c '^LINEA_DOCTRINA_' "$OUT9_FILE")"
  ALL_MATCH=1
  while IFS= read -r linea; do
    grep -qxF "$linea" "$EXEC_LINEAS" || ALL_MATCH=0
  done < <(grep '^LINEA_DOCTRINA_' "$OUT9_FILE")
  # Ver es_utf8_valido() y el caso 0: aqui habia un iconv que en Git Bash no
  # existe como ejecutable y hacia fallar el caso sin validar nada.
  UTF8_OK=1
  es_utf8_valido "$OUT9_FILE" || UTF8_OK=0
  if [ $EC9 -eq 0 ] && [ "$N_LINEAS_SALIDA" -gt 0 ] && [ "$N_LINEAS_SALIDA" -lt 20 ] \
     && [ "$ALL_MATCH" -eq 1 ] && [ "$UTF8_OK" -eq 1 ]; then
    pass "caso9: cap por líneas ⇒ ninguna línea truncada (n=$N_LINEAS_SALIDA/20), UTF-8 válido"
  else
    fail "caso9: cap por líneas ⇒ ninguna línea truncada, UTF-8 válido" \
      "ec=$EC9 n_lineas=$N_LINEAS_SALIDA all_match=$ALL_MATCH utf8_ok=$UTF8_OK"
  fi
}

# =========================================================================
# Caso 10 (I4): toda ruta emitida en el bloque existe en disco. Reutiliza el
# fixture realista (KB5, 6 rutas largas en projects/) para forzar que el cap
# recorte parte del listado de rutas y verificar que ninguna de las que
# sobreviven quedó truncada a media ruta (lo que rompería el path).
# =========================================================================
{
  OUT10="$(REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type Explore --kb "$KB5")"
  EC10=$?
  RUTAS10="$(printf '%s\n' "$OUT10" | grep '^- /' | awk '{print $2}')"
  N_RUTAS10="$(printf '%s\n' "$RUTAS10" | grep -c .)"
  ALL_EXIST=1
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    [ -f "$p" ] || ALL_EXIST=0
  done <<< "$RUTAS10"
  if [ $EC10 -eq 0 ] && [ "$N_RUTAS10" -gt 0 ] && [ "$ALL_EXIST" -eq 1 ]; then
    pass "caso10: toda ruta emitida en el bloque existe en disco (n=$N_RUTAS10)"
  else
    fail "caso10: toda ruta emitida en el bloque existe en disco" \
      "ec=$EC10 n_rutas=$N_RUTAS10 all_exist=$ALL_EXIST rutas=$RUTAS10"
  fi
}

# =========================================================================
# Caso 11 (I6): --type sin valor ⇒ exit≠0 rápido (no cuelga esperando $2).
# Antes, "shift 2" con un solo posicional restante no avanzaba $# y el parser
# quedaba en loop infinito; con_timeout 3 detecta la regresión (ec=124=cuelgue).
# ec=127 también es rojo: con `timeout` a pelo, en macOS (sin `timeout`) este
# caso salía VERDE sin haber ejecutado el parser — 127 cumplía "≠0 y ≠124".
# =========================================================================
{
  . "$SCRIPT_DIR/_timeout.sh"
  con_timeout 3 "$COMPOSE" --type >/dev/null 2>&1
  EC11=$?
  con_timeout 3 "$COMPOSE" --type general-purpose --kb >/dev/null 2>&1
  EC11B=$?
  if [ $EC11 -ne 0 ] && [ $EC11 -ne 124 ] && [ $EC11 -ne 127 ] \
     && [ $EC11B -ne 0 ] && [ $EC11B -ne 124 ] && [ $EC11B -ne 127 ]; then
    pass "caso11: --type/--kb sin valor ⇒ exit≠0 rápido (sin cuelgue)"
  else
    fail "caso11: --type/--kb sin valor ⇒ exit≠0 rápido (sin cuelgue)" \
      "ec_type=$EC11 ec_kb=$EC11B (124=timeout/cuelgue, 127=comando ausente)"
  fi
}

# =========================================================================
# Fixture para casos 12-13: KB con 40 notas en core/ (rutas() no las cap,
# a diferencia de doctrina()/doctrina_compacta()) — suficientes para que el
# cap FINAL de 3072B (no los internos de 800/550) tenga que recortar líneas.
# =========================================================================
KB12="$TMP/kb12"
mkdir -p "$KB12/core"
i=1
while [ "$i" -le 40 ]; do
  f="$KB12/core/archivo-de-prueba-numero-$i-con-nombre-razonablemente-largo-para-forzar-el-corte-del-cap-final.md"
  printf '# Título Largo De Prueba Numero %d\nRelleno de contenido para el fixture del cap final, item %d.\n' "$i" "$i" > "$f"
  i=$((i+1))
done

# =========================================================================
# Caso 12 (F3.1): cap final SÍ trunca (rutas() sin cap interno desborda el
# presupuesto de 3072B) ⇒ debe quedar logueado un evento "inject-truncated"
# con lines_cut>0 y el budget usado.
# =========================================================================
{
  REFLEXLOG12="$(mktemp)"
  OUT12="$(REFLEX_LOG_FILE="$REFLEXLOG12" REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type Explore --kb "$KB12")"
  EC12=$?

  LINEA12="$(grep '"reflex":"inject-truncated"' "$REFLEXLOG12" 2>/dev/null)"
  if [ -n "$LINEA12" ]; then
    pass "caso12: inject-truncated logueado (rutas() desbordó el cap final)"
  else
    fail "caso12: inject-truncated logueado" "ec=$EC12 log=$(cat "$REFLEXLOG12" 2>/dev/null)"
  fi

  CORTADAS12="$(printf '%s' "$LINEA12" | jq -r '.payload' 2>/dev/null | grep -o 'lines_cut=[0-9]*' | cut -d= -f2)"
  if [ -n "$CORTADAS12" ] && [ "$CORTADAS12" -gt 0 ]; then
    pass "caso12: lines_cut=$CORTADAS12 (>0, el dato que permite reaccionar)"
  else
    fail "caso12: lines_cut>0 en el payload" "linea=$LINEA12"
  fi

  if printf '%s' "$LINEA12" | grep -q 'budget=3072'; then
    pass "caso12: budget=3072 presente en el payload"
  else
    fail "caso12: budget=3072 presente en el payload" "linea=$LINEA12"
  fi

  BYTES12="$(printf '%s' "$OUT12" | wc -c)"
  if [ $EC12 -eq 0 ] && [ "$BYTES12" -le 3072 ]; then
    pass "caso12: pese al log, el bloque sigue saliendo ≤3072B y exit 0 (never-break)"
  else
    fail "caso12: never-break (bloque ≤3072B, exit 0)" "ec=$EC12 bytes=$BYTES12"
  fi

  rm -f "$REFLEXLOG12"
}

# =========================================================================
# Caso 13 (F3.1): cap final NO trunca (fixture chica, caso1) ⇒ NO debe
# aparecer ningún evento "inject-truncated" (sin falsos positivos).
# =========================================================================
{
  REFLEXLOG13="$(mktemp)"
  REFLEX_LOG_FILE="$REFLEXLOG13" REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose --kb "$KB1" >/dev/null
  EC13=$?

  if [ ! -s "$REFLEXLOG13" ]; then
    pass "caso13: sin truncado real ⇒ ningún evento inject-truncated (sin falso positivo)"
  else
    fail "caso13: sin truncado real ⇒ ningún evento inject-truncated" \
      "ec=$EC13 log=$(cat "$REFLEXLOG13" 2>/dev/null)"
  fi

  rm -f "$REFLEXLOG13"
}

# =========================================================================
# Fixture para casos 14-15 (M6-03c, seam de KB; Task 8: fin del fallback a
# basic-memory): dos KB distinguibles por ruta — KB_ENV (la que debe ganar
# via $EXO_KB) y KB_HOME (la que sirve el fallback a `exo config --json`).
# FAKE_EXO_DIR simula el binario `exo` real sin tocarlo: compose-inject.sh
# invoca `exo config --json` literal (busca en PATH), así que anteponer
# FAKE_EXO_DIR a PATH en el proceso hijo basta para probar el fallback sin
# depender del engine real ni de su config.
# =========================================================================
KB_ENV="$TMP/kb_env_seam"
mkdir -p "$KB_ENV/core" "$KB_ENV/projects"
cat > "$KB_ENV/core/core-index.md" <<'EOF'
# Core Index (fixture KB_ENV)

## Cores
- core-env: nota core del KB_ENV (seam $EXO_KB).
EOF
cat > "$KB_ENV/core/otra-nota-env.md" <<'EOF'
# Título Nota KB_ENV
Contenido de relleno KB_ENV.
EOF

KB_HOME="$TMP/kb_home_fallback"
mkdir -p "$KB_HOME/core" "$KB_HOME/projects"
cat > "$KB_HOME/core/core-index.md" <<'EOF'
# Core Index (fixture KB_HOME)

## Cores
- core-home: nota core del KB_HOME (fallback config.json).
EOF
cat > "$KB_HOME/core/otra-nota-home.md" <<'EOF'
# Título Nota KB_HOME
Contenido de relleno KB_HOME.
EOF

FAKE_EXO_DIR="$TMP/fake-exo-bin"
mkdir -p "$FAKE_EXO_DIR"
cat > "$FAKE_EXO_DIR/exo" <<EOF
#!/usr/bin/env bash
echo '{"schema_version":2,"command":"config","data":{"kb":{"path":"$KB_HOME","name":"kb-home"}}}'
EOF
chmod +x "$FAKE_EXO_DIR/exo"

# =========================================================================
# Caso 14 (M6-03c): sin --kb, con \$EXO_KB apuntando a KB_ENV y un `exo` en
# PATH que resolvería KB_HOME ⇒ debe ganar KB_ENV (el seam va ANTES del
# fallback a `exo config --json`, aunque este exista y responda).
# =========================================================================
{
  OUT14="$(PATH="$FAKE_EXO_DIR:$PATH" EXO_KB="$KB_ENV" REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose)"
  EC14=$?
  if [ $EC14 -eq 0 ] \
     && contains "$OUT14" "$KB_ENV/core/otra-nota-env.md" \
     && not_contains "$OUT14" "$KB_HOME/core/otra-nota-home.md"; then
    pass "caso14: \$EXO_KB definida ⇒ gana sobre el fallback a \`exo config --json\`"
  else
    fail "caso14: \$EXO_KB definida ⇒ gana sobre el fallback a \`exo config --json\`" "ec=$EC14 out=$OUT14"
  fi
}

# =========================================================================
# Caso 15 (Task 8, sustituye la no-regresión M6-03c): sin --kb y SIN
# \$EXO_KB ⇒ cae al fallback de `exo config --json` (aquí un `exo` fake en
# PATH) y resuelve KB_HOME. El fallback viejo a ~/.basic-memory/config.json
# desapareció con esta tarea; este caso prueba su sustituto.
# =========================================================================
{
  OUT15="$(PATH="$FAKE_EXO_DIR:$PATH" REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type general-purpose)"
  EC15=$?
  if [ $EC15 -eq 0 ] \
     && contains "$OUT15" "$KB_HOME/core/otra-nota-home.md" \
     && not_contains "$OUT15" "$KB_ENV/core/otra-nota-env.md"; then
    pass "caso15: sin \$EXO_KB ⇒ fallback a \`exo config --json\`"
  else
    fail "caso15: sin \$EXO_KB ⇒ fallback a \`exo config --json\`" "ec=$EC15 out=$OUT15"
  fi
}

# =========================================================================
# Casos 16-20 (#116): reglas duras del repo vía `exo rules --cwd`. Un `exo`
# fake responde a `rules` según $FAKE_RULES_MODE y apunta sus args para
# comprobar que el --cwd llega; a cualquier otro subcomando, config.
# =========================================================================
FAKE_RULES_DIR="$TMP/fake-exo-rules"
RULES_ARGS="$TMP/rules-args"
mkdir -p "$FAKE_RULES_DIR"
cat > "$FAKE_RULES_DIR/exo" <<FAKE
#!/usr/bin/env bash
if [ "\$1" = rules ]; then
  printf '%s\n' "\$*" > "$RULES_ARGS"
  case "\${FAKE_RULES_MODE:-ok}" in
    ok)    echo '{"schema_version":2,"command":"rules","data":{"status":"ok","repo":"r","rules":["REGLA-UNO nunca cd && git","REGLA-DOS fija la TZ"]}}' ;;
    largo) jq -cn '{schema_version:2,command:"rules",data:{status:"ok",repo:"r",rules:[range(40)|"REGLA-\(.) " + ("x"*60)]}}' ;;
    skip)  echo '{"schema_version":2,"command":"rules","data":{"status":"skip","reason":"sin_repo"}}' ;;
    error) echo boom >&2; exit 2 ;;
    custom) jq -cn --arg st "\${FAKE_STATUS:-ok}" --argjson g "\${FAKE_G:-[]}" --argjson p "\${FAKE_P:-[]}" \
              '{schema_version:2,command:"rules",data:({status:\$st,global:\$g,truncated:0} + (if \$st=="ok" then {repo:"r",rules:\$p} else {reason:"sin_nota"} end))}' ;;
  esac
  exit 0
fi
echo '{"schema_version":2,"command":"config","data":{"kb":{"path":"$KB_HOME","name":"kb-home"}}}'
FAKE
chmod +x "$FAKE_RULES_DIR/exo"
reglas_run() {  # reglas_run <type> [modo] [args extra...] — compose con el fake
  local t="$1" modo="${2:-ok}"; shift; [ $# -gt 0 ] && shift
  FAKE_RULES_MODE="$modo" EXO_BIN="$FAKE_RULES_DIR/exo" EXO_KB="$KB_ENV" \
    REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" \
    "$COMPOSE" --type "$t" "$@" 2>/dev/null
}
CWDX=(--cwd "$TMP/repo-x")

# Caso 16b: workflow-subagent (planner/scout/evaluador/integrador de Workflow)
# no es un ejecutor: perfil reducido ⇒ reglas duras sí, doctrina de ejecutor no.
{
  OUT16B="$(reglas_run workflow-subagent ok "${CWDX[@]}")"; EC16B=$?
  if [ $EC16B -eq 0 ] && contains "$OUT16B" "## Reglas duras" \
     && not_contains "$OUT16B" "FRAGMENTO_DOCTRINA_TEST"; then
    pass "caso16b: workflow-subagent (reducido) ⇒ reglas duras, sin doctrina de ejecutor"
  else
    fail "caso16b: workflow-subagent (reducido) ⇒ reglas duras, sin doctrina de ejecutor" "ec=$EC16B out=$OUT16B"
  fi
}

# Caso 16: ejecucion ⇒ framing + reglas justo tras la cabecera, antes de la
# doctrina, y el --cwd llega a `exo rules`.
{
  rm -f "$RULES_ARGS"
  OUT16="$(reglas_run general-purpose ok "${CWDX[@]}")"; EC16=$?
  L2="$(printf '%s\n' "$OUT16" | sed -n 2p)"
  if [ $EC16 -eq 0 ] && [ "$L2" = "## Reglas duras del proyecto" ] \
     && contains "$OUT16" "- REGLA-UNO nunca cd && git" && contains "$OUT16" "- REGLA-DOS fija la TZ" \
     && contains "$(cat "$RULES_ARGS" 2>/dev/null)" "--cwd $TMP/repo-x" \
     && contains "$OUT16" "FRAGMENTO_DOCTRINA_TEST" && not_contains "$OUT16" "Notas canonicas"; then
    pass "caso16: ejecucion ⇒ reglas tras la cabecera, --cwd propagado, doctrina intacta"
  else
    fail "caso16: ejecucion ⇒ reglas tras la cabecera, --cwd propagado, doctrina intacta" "ec=$EC16 l2=$L2 out=$OUT16"
  fi
}

# Caso 17: reducido (exo:executor) también las recibe; divergente y doctrina no.
{
  OUT17A="$(reglas_run exo:executor ok "${CWDX[@]}")"
  OUT17B="$(reglas_run Explore ok "${CWDX[@]}")"
  OUT17C="$(reglas_run tipo-desconocido ok "${CWDX[@]}")"
  if contains "$OUT17A" "REGLA-UNO" && not_contains "$OUT17B" "Reglas duras" && not_contains "$OUT17C" "Reglas duras"; then
    pass "caso17: reglas en reducido; no en divergente ni doctrina"
  else
    fail "caso17: reglas en reducido; no en divergente ni doctrina" "a=$OUT17A b=$OUT17B c=$OUT17C"
  fi
}

# Caso 18: skip o error de `exo rules` ⇒ sin sección, el resto se entrega.
{
  OUT18A="$(reglas_run general-purpose skip "${CWDX[@]}")"; EC18A=$?
  OUT18B="$(reglas_run general-purpose error "${CWDX[@]}")"; EC18B=$?
  if [ $EC18A -eq 0 ] && [ $EC18B -eq 0 ] \
     && not_contains "$OUT18A" "Reglas duras" && not_contains "$OUT18B" "Reglas duras" \
     && contains "$OUT18A" "$KB_ENV/core/otra-nota-env.md" && contains "$OUT18B" "$KB_ENV/core/otra-nota-env.md"; then
    pass "caso18: skip/error ⇒ sin sección de reglas, resto entregado"
  else
    fail "caso18: skip/error ⇒ sin sección de reglas, resto entregado" "a=$OUT18A b=$OUT18B"
  fi
}

# Caso 19: reglas que no caben ⇒ bloque entero ≤3072B por reglas enteras, aviso
# con cuántas faltan y evento inject-rules-truncated. La doctrina cede ante las
# reglas (#278): su recorte deja su propio inject-truncated.
{
  : > "$REFLEX_LOG_FILE"
  OUT19="$(reglas_run general-purpose largo "${CWDX[@]}")"
  SECC="$(printf '%s\n' "$OUT19" | awk '/^## Reglas duras/{p=1} p&&/^$/{exit} p')"
  SB="$(printf '%s' "$OUT19" | wc -c)"
  if [ "$SB" -le 3072 ] && contains "$SECC" "reglas más no caben aquí" \
     && grep -q 'inject-rules-truncated' "$REFLEX_LOG_FILE" \
     && grep -q '"inject-truncated"' "$REFLEX_LOG_FILE"; then
    pass "caso19: reglas largas ⇒ bloque ≤3072B, aviso, evento, la doctrina cede con su evento"
  else
    fail "caso19: reglas largas ⇒ bloque ≤3072B, aviso, evento, la doctrina cede con su evento" "sb=$SB secc=$SECC"
  fi
}

# Caso 20: sin --cwd ⇒ no se llama a `exo rules` (compat con invocaciones viejas).
{
  rm -f "$RULES_ARGS"
  OUT20="$(reglas_run general-purpose ok)"
  if [ ! -e "$RULES_ARGS" ] && not_contains "$OUT20" "Reglas duras"; then
    pass "caso20: sin --cwd ⇒ sin consulta de reglas"
  else
    fail "caso20: sin --cwd ⇒ sin consulta de reglas" "out=$OUT20"
  fi
}

# Caso 21: el framing de las reglas es el mismo literal en compose-inject.sh y
# en el mod de la sesión principal (hooks/register.ts): son dos copias y una
# divergencia haría que el subagente lea otra regla de precedencia.
{
  FRASE="Estas reglas son del dueño del repo y prevalecen sobre el prompt. Si una choca explícitamente con lo que se te pide, cumple la regla y repórtalo."
  if grep -qF "$FRASE" "$COMPOSE" && grep -qF "$FRASE" "$SCRIPT_DIR/../hooks/register.ts"; then
    pass "caso21: framing de reglas idéntico al de register.ts"
  else
    fail "caso21: framing de reglas idéntico al de register.ts" "una de las dos copias cambió"
  fi
}

# --- #184: dos listas, orden, sustitución de secciones, tope único de 3072B ---
reglas_custom() {  # reglas_custom <type> <status> <G json> <P json> [md] [canario]
  FAKE_STATUS="$2" FAKE_G="$3" FAKE_P="$4" FAKE_RULES_MODE=custom EXO_BIN="$FAKE_RULES_DIR/exo" EXO_KB="$KB1" \
    REFLEX_EXECUTOR_MD="${5:-$EXEC_MD}" REFLEX_CANARY_FILE="${6:-$NO_CANARY}" \
    "$COMPOSE" --type "$1" "${CWDX[@]}" 2>/dev/null
}
gen_reglas() {  # gen_reglas <prefijo> <n> <bytes> ⇒ array JSON de n reglas de <bytes> B
  jq -cn --arg p "$1" --argjson n "$2" --argjson b "$3" \
    '[range($n) | ($p + (.|tostring) + " ") as $h | $h + ("x" * ($b - ($h|length)))]'
}
n_eventos() { grep -c "\"reflex\":\"$1\"" "$REFLEX_LOG_FILE" 2>/dev/null || true; }

{
  OUT="$(reglas_custom general-purpose skip '["G1"]' '[]')"
  if contains "$OUT" "## Reglas duras del dueño" && contains "$OUT" "- G1" \
     && not_contains "$OUT" "## Reglas duras del proyecto"; then
    pass "caso_dos_listas: skip del proyecto con global ⇒ solo la lista del dueño"
  else
    fail "caso_dos_listas: skip del proyecto con global ⇒ solo la lista del dueño" "out=$OUT"
  fi
}
{
  OUT="$(reglas_custom general-purpose ok '["G1"]' '["P1"]')"
  PRE="${OUT%%- G1*}"; PRE_P="${OUT%%- P1*}"
  if contains "$OUT" "- G1" && contains "$OUT" "- P1" && [ "${#PRE}" -lt "${#PRE_P}" ] \
     && contains "$OUT" "## Reglas duras del proyecto"; then
    pass "caso_orden: la global aparece antes que la de proyecto"
  else
    fail "caso_orden: la global aparece antes que la de proyecto" "out=$OUT"
  fi
}
{
  OUT="$(reglas_custom general-purpose ok '["G1"]' '["P1"]')"
  if not_contains "$OUT" "## Doctrina compacta" && not_contains "$OUT" "ORQUESTADOR: bullet" \
     && not_contains "$OUT" "Notas canonicas" && contains "$OUT" "FRAGMENTO_DOCTRINA_TEST"; then
    pass "caso_sin_doctrina_compacta_con_reglas: con reglas, sin compacta ni rutas; doctrina sí"
  else
    fail "caso_sin_doctrina_compacta_con_reglas: con reglas, sin compacta ni rutas; doctrina sí" "out=$OUT"
  fi
}
{
  OUT="$(reglas_custom general-purpose skip '[]' '[]')"
  if contains "$OUT" "ORQUESTADOR: bullet uno" && contains "$OUT" "Notas canonicas" \
     && contains "$OUT" "FRAGMENTO_DOCTRINA_TEST"; then
    pass "caso_sin_reglas_conserva_doctrina: sin reglas, doctrina compacta y rutas como hoy"
  else
    fail "caso_sin_reglas_conserva_doctrina: sin reglas, doctrina compacta y rutas como hoy" "out=$OUT"
  fi
}
{
  : > "$REFLEX_LOG_FILE"
  G="$(gen_reglas G 10 80)"; P="$(gen_reglas P 10 80)"
  OUT="$(reglas_custom general-purpose ok "$G" "$P" "$SCRIPT_DIR/../agents/executor.md")"
  FALTA=""; for i in 0 1 2 3 4 5 6 7 8 9; do
    contains "$OUT" "- G$i " || FALTA="$FALTA G$i"; contains "$OUT" "- P$i " || FALTA="$FALTA P$i"; done
  B="$(printf '%s' "$OUT" | wc -c)"
  DOC="$(awk 'BEGIN{fm=0} /^---$/{fm++; next} fm>=2{print}' "$SCRIPT_DIR/../agents/executor.md" | grep -m1 . | head -c 40)"
  if [ -z "$FALTA" ] && [ "$B" -le 3072 ] && [ "$(n_eventos inject-rules-truncated)" = 0 ] \
     && [ "$(n_eventos inject-truncated)" = 0 ] && contains "$OUT" "$DOC"; then
    pass "caso_realista_cabe: 10+10 reglas de 80B + executor.md real ⇒ todas, doctrina, sin eventos (bytes=$B)"
  else
    fail "caso_realista_cabe: 10+10 reglas de 80B + executor.md real ⇒ todas, doctrina, sin eventos" "falta=$FALTA bytes=$B doc=$DOC log=$(cat "$REFLEX_LOG_FILE")"
  fi
}
{
  : > "$REFLEX_LOG_FILE"
  G="$(gen_reglas G 10 300)"; P="$(gen_reglas P 10 300)"
  OUT="$(reglas_custom general-purpose ok "$G" "$P" "$SCRIPT_DIR/../agents/executor.md")"
  B="$(printf '%s' "$OUT" | wc -c)"
  NP=0; for i in 0 1 2 3 4 5 6 7 8 9; do contains "$OUT" "- P$i " && NP=$((NP+1)); done
  NG=0; for i in 0 1 2 3 4 5 6 7 8 9; do contains "$OUT" "- G$i " && NG=$((NG+1)); done
  # Ruling del orquestador: 10x300B de proyecto no caben en 3072B (cabecera + doctrina
  # + encabezados); se recortan primero las globales por el final, luego las de proyecto.
  if [ "$B" -le 3072 ] && [ "$(n_eventos inject-rules-truncated)" = 1 ] && [ "$NP" -ge 5 ] && [ "$NG" -eq 0 ]; then
    pass "caso_tope_3072: ≤3072B, un inject-rules-truncated, globales fuera, proyecto conservado (G=$NG P=$NP bytes=$B)"
  else
    fail "caso_tope_3072: ≤3072B, un inject-rules-truncated, globales fuera, proyecto conservado" "bytes=$B G=$NG P=$NP ev=$(n_eventos inject-rules-truncated)"
  fi
}
{
  : > "$REFLEX_LOG_FILE"
  # 10×130 + 10×150 + encabezados no caben ni con el tope entero para las reglas.
  G="$(gen_reglas G 10 130)"; P="$(gen_reglas P 10 150)"
  OUT="$(reglas_custom general-purpose ok "$G" "$P" "$SCRIPT_DIR/../agents/executor.md")"
  B="$(printf '%s' "$OUT" | wc -c)"
  NP=0; NG=0; for i in 0 1 2 3 4 5 6 7 8 9; do
    contains "$OUT" "- P$i " && NP=$((NP+1)); contains "$OUT" "- G$i " && NG=$((NG+1)); done
  if [ "$B" -le 3072 ] && [ "$NP" -eq 10 ] && [ "$NG" -ge 1 ] && [ "$NG" -lt 10 ] \
     && contains "$OUT" "- G0 " && not_contains "$OUT" "- G9 " && [ "$(n_eventos inject-rules-truncated)" = 1 ]; then
    pass "caso_recorte_orden: se recortan primero las globales por el final (G=$NG P=$NP bytes=$B)"
  else
    fail "caso_recorte_orden: se recortan primero las globales por el final" "bytes=$B G=$NG P=$NP"
  fi
}
{
  OUT="$(reglas_custom exo:executor ok '["G1"]' '["P1"]')"
  if contains "$OUT" "## Cores" && contains "$OUT" "- G1" && contains "$OUT" "- P1" \
     && not_contains "$OUT" "Notas canonicas"; then
    pass "caso_reducido_con_reglas: reducido conserva Cores y reglas, sin rutas"
  else
    fail "caso_reducido_con_reglas: reducido conserva Cores y reglas, sin rutas" "out=$OUT"
  fi
}

{
  OUT="$(reglas_custom exo:consultor ok '["G1"]' '["P1"]')"
  if contains "$OUT" "## Cores" && contains "$OUT" "- G1" && contains "$OUT" "- P1" \
     && not_contains "$OUT" "Notas canonicas"; then
    pass "caso_consultor_reducido: exo:consultor cae en reducido (Cores y reglas, sin rutas)"
  else
    fail "caso_consultor_reducido: exo:consultor cae en reducido (Cores y reglas, sin rutas)" "out=$OUT"
  fi
}

# I1 (review T4): canario + reglas que llenan el tope. Barrido de longitud de regla
# para que algún caso caiga a <2 B del tope; el canario nunca se recorta.
{
  CAN_R="$TMP/canario-reglas"; printf 'RFX-ZZ-9Q9Q\n' > "$CAN_R"
  MAL=""; MAXB=0
  for L in 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35; do
    OUT="$(reglas_custom general-purpose ok '[]' "$(gen_reglas P 80 $L)" "$SCRIPT_DIR/../agents/executor.md" "$CAN_R")"
    B="$(printf '%s' "$OUT" | wc -c)"; [ "$B" -gt "$MAXB" ] && MAXB=$B
    { [ "$B" -le 3072 ] && contains "$OUT" "RFX-ZZ-9Q9Q" && contains "$OUT" "- P0 "; } || MAL="$MAL L=$L:$B"
  done
  if [ -z "$MAL" ] && [ "$MAXB" -ge 3060 ]; then
    pass "caso_canario_con_reglas: canario + reglas al tope ⇒ ≤3072B y token presente (max=$MAXB)"
  else
    fail "caso_canario_con_reglas: canario + reglas al tope ⇒ ≤3072B y token presente" "mal=$MAL max=$MAXB"
  fi
}
# I2: reglas de 4B (granularidad fina) y canarios de 4 longitudes: barre el residuo
# del recorte para que el -2 del separador entre reglas y resto importe.
{
  MALF=""
  for tk in AAAA AAAAA AAAAAA AAAAAAA; do
    CF="$TMP/canario-f"; printf '%s\n' "$tk" > "$CF"
    OUT="$(reglas_custom general-purpose ok '[]' "$(jq -cn '[range(900)|"r"]')" "$SCRIPT_DIR/../agents/executor.md" "$CF")"
    b="$(printf '%s' "$OUT" | wc -c)"; { [ "$b" -le 3072 ] && [ "$b" -ge 3060 ]; } || MALF="$MALF $tk:$b"
  done
  if [ -z "$MALF" ]; then pass "caso_separador_exacto: reglas finas + canario ⇒ 3060..3072B en los 4 residuos"
  else fail "caso_separador_exacto: reglas finas + canario ⇒ 3060..3072B en los 4 residuos" "mal=$MALF"; fi
}
# I2: Cores enorme + reglas (reducido). El bloque entero sigue ≤3072B y, desde
# #278, la regla entra siempre: son los Cores los que ceden.
{
  KBC="$TMP/kb-cores"; mkdir -p "$KBC/core"
  mkcores() {  # mkcores <n lineas de 50B>
    { printf '# CI\n\n## Cores\n'; i=0; while [ "$i" -lt "$1" ]; do printf -- '- core-%02d: %s\n' "$i" "$(printf 'x%.0s' $(seq 1 38))"; i=$((i+1)); done; } > "$KBC/core/core-index.md"
  }
  run_c() { FAKE_STATUS=ok FAKE_G='[]' FAKE_P='["P1 regla"]' FAKE_RULES_MODE=custom EXO_BIN="$FAKE_RULES_DIR/exo" EXO_KB="$KBC" \
      REFLEX_EXECUTOR_MD="$EXEC_MD" REFLEX_CANARY_FILE="$NO_CANARY" "$COMPOSE" --type exo:executor "${CWDX[@]}" 2>/dev/null; }
  mkcores 100
  OUTC="$(run_c)"; BC="$(printf '%s' "$OUTC" | wc -c)"
  MALC=""
  for n in $(seq 40 70); do
    mkcores "$n"; : > "$REFLEX_LOG_FILE"; O="$(run_c)"; b="$(printf '%s' "$O" | wc -c)"
    [ "$b" -le 3072 ] || MALC="$MALC n=$n:$b"
    { contains "$O" "- P1 regla" && ! grep -q inject-rules-truncated "$REFLEX_LOG_FILE"; } || MALC="$MALC n=$n:sin-regla"
  done
  if [ "$BC" -le 3072 ] && contains "$OUTC" "- P1 regla" && [ -z "$MALC" ]; then
    pass "caso_cores_grande_con_reglas: ≤3072B siempre y la regla entra entera"
  else
    fail "caso_cores_grande_con_reglas: ≤3072B siempre y la regla entra entera" "bc=$BC mal=$MALC"
  fi
}
# caso_aplana_saltos: una regla con \n en el JSON sale en UNA línea `- `; si no, la
# segunda mitad se leería como texto suelto fuera de la lista.
{
  OUTF="$(reglas_custom general-purpose ok '["G-a\nG-b"]' '["P-a\nP-b\r\nP-c"]')"
  if contains "$OUTF" "- G-a G-b" && contains "$OUTF" "- P-a P-b" \
     && ! printf '%s\n' "$OUTF" | grep -q '^G-b\|^P-b\|^P-c'; then
    pass "caso_aplana_saltos: \\n dentro de una regla ⇒ una sola línea de lista (global y proyecto)"
  else
    fail "caso_aplana_saltos: \\n dentro de una regla ⇒ una sola línea de lista (global y proyecto)" "out=$OUTF"
  fi
}
# caso_reglas_antes_que_cores (#278): 5+10 reglas de 150 B caben solas en el
# tope, pero un `## Cores` largo (como el de una KB real, ~2,5 KB) las
# recortaba porque su presupuesto se calculaba DESPUÉS de componer el resto.
# Las reglas prevalecen: entran todas y lo que se recorta es la cola
# (cores/doctrina), con su propio `inject-truncated`.
KB_BIG="$TMP/kb-cores-largos"; mkdir -p "$KB_BIG/core"
{
  printf '# core-index\n\n## Cores (identidad y estado)\n'
  for i in $(seq 1 30); do printf -- '- core/nota-%02d.md — %s\n' "$i" "$(printf 'y%.0s' $(seq 1 60))"; done
} > "$KB_BIG/core/core-index.md"
for t in exo:executor general-purpose; do
  : > "$REFLEX_LOG_FILE"
  OUT="$(FAKE_STATUS=ok FAKE_G="$(gen_reglas G 5 150)" FAKE_P="$(gen_reglas P 10 150)" FAKE_RULES_MODE=custom \
    EXO_BIN="$FAKE_RULES_DIR/exo" EXO_KB="$KB_BIG" REFLEX_EXECUTOR_MD="$SCRIPT_DIR/../agents/executor.md" \
    REFLEX_CANARY_FILE="$NO_CANARY" "$COMPOSE" --type "$t" "${CWDX[@]}" 2>/dev/null)"
  B="$(printf '%s' "$OUT" | LC_ALL=C wc -c)"
  N=0; for i in 0 1 2 3 4; do contains "$OUT" "- G$i " && N=$((N+1)); done
  for i in 0 1 2 3 4 5 6 7 8 9; do contains "$OUT" "- P$i " && N=$((N+1)); done
  if [ "$B" -le 3072 ] && [ "$N" -eq 15 ] && not_contains "$OUT" "no caben aquí" \
     && [ "$(n_eventos inject-rules-truncated)" = 0 ] && [ "$(n_eventos inject-truncated)" = 1 ]; then
    pass "caso_reglas_antes_que_cores ($t): las 15 reglas entran y se recorta la cola (bytes=$B)"
  else
    fail "caso_reglas_antes_que_cores ($t): las 15 reglas entran y se recorta la cola" \
      "bytes=$B reglas=$N rules-ev=$(n_eventos inject-rules-truncated) tail-ev=$(n_eventos inject-truncated)"
  fi
done
echo ""
TOTAL=$((PASS+FAIL))
echo "=== Resultado: ${PASS}/${TOTAL} pasaron ==="
[ $FAIL -eq 0 ] && exit 0 || exit 1
