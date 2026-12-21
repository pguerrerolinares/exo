#!/usr/bin/env bash
# Test de secciones-check. Repos git reales en mktemp -d con un origin falso
# (refs/remotes/origin/*, sin HEAD): el script mide sobre la base, no sobre el
# índice local.
set -uo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
CHECK="${SCRIPT_DIR}/../skills/secciones/scripts/secciones-check"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0
pass() { printf '[PASS] %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '[FAIL] %s — %s\n' "$1" "$2"; FAIL=$((FAIL+1)); }

G() { git -c user.name=t -c user.email=t@t.local -c core.quotePath=false "$@"; }
N=0
# nuevo_repo: deja el cwd en un repo con src/x/{a.py,b.py}, src/y/c.py y
# src/x/ig_dir/c.py, origin/main = HEAD.
nuevo_repo() {
  N=$((N+1)); R="$TMP/r$N"
  mkdir -p "$R"; cd "$R" || exit 1
  git init -q -b main; echo m.md > .git/info/exclude
  mkdir -p src/x/ig_dir src/y
  echo a > src/x/a.py; echo b > src/x/b.py; echo c > src/y/c.py; echo i > src/x/ig_dir/c.py
  G add -A; G commit -q -m init
  git update-ref refs/remotes/origin/main HEAD
}
# mapa <fichero> <<< contenido: cabecera válida + lo que llegue por stdin
mapa() { { printf '# Mapa\n\nMedido: abc1234 2026-12-21\n\n'; cat; } > "$1"; }
sec() { # sec ID  y las pathspecs por stdin
  printf '### %s — t\n\nOla: 1\n\n```pathspec\n' "$1"; cat; printf '```\n\n'
}
fuera() { printf '```pathspec fuera\n'; cat; printf '```\n\n'; }

# esperar <nombre> <rc esperado> <fragmento stdout|-> <comando...>
esperar() {
  local nombre="$1" rc_e="$2" frag="$3"; shift 3
  local out err rc
  out="$("$@" 2>"$TMP/err")"; rc=$?; err="$(cat "$TMP/err")"
  if [ "$rc" -ne "$rc_e" ]; then fail "$nombre" "rc=$rc esperado $rc_e out=[$out] err=[$err]"; return; fi
  case "$frag" in
    -) ;;
    VACIO) [ -z "$out" ] || { fail "$nombre" "stdout no vacío: [$out]"; return; } ;;
    *) case "$out" in *"$frag"*) ;; *) fail "$nombre" "falta [$frag] en [$out]"; return ;; esac ;;
  esac
  if [ "$rc_e" -eq 2 ]; then
    case "$err" in "secciones-check: "*) ;; *) fail "$nombre" "stderr sin prefijo: [$err]"; return ;; esac
  fi
  pass "$nombre"
}

nuevo_repo
{ sec A <<<$'src/x/\n'; sec B <<<$'src/y/\n'; } | mapa m.md
esperar "limpio" 0 VACIO "$CHECK" m.md
( cd src/y && esperar "limpio desde subdirectorio con mapa relativo" 0 VACIO "$CHECK" ../../m.md )

{ sec A <<<$'src/x/\nsrc/y/'; sec B <<<$'src/y/'; } | mapa m.md
esperar "duplicado" 1 "duplicado: src/y/c.py en A y B" "$CHECK" m.md

{ sec A <<<$'src/x/\n:(exclude)src/x/ig*\nsrc/y/'; sec B <<<$'src/x/ig*'; } | mapa m.md
esperar "exclude" 0 VACIO "$CHECK" m.md

{ sec A <<<$'src/x/a.py\nsrc/x/b.py\nsrc/y/'; sec B <<<$'src/x/ig*'; } | mapa m.md
esperar "estrella_cruza" 0 VACIO "$CHECK" m.md

# no ASCII y espacio
echo n > 'src/x/ñ.py'; echo e > 'src/x/con espacio.py'
G add -A; G commit -q -m nombres; git update-ref refs/remotes/origin/main HEAD
{ sec A <<<$'src/x/a.py\nsrc/x/b.py\nsrc/x/ig_dir/\nsrc/y/'; } | mapa m.md
esperar "no_ascii_y_espacio huerfano ñ" 1 "huerfano: src/x/ñ.py" "$CHECK" m.md
esperar "no_ascii_y_espacio huerfano espacio" 1 "huerfano: src/x/con espacio.py" "$CHECK" m.md
G checkout -q -b feat
echo z >> 'src/x/ñ.py'; G commit -qam ñ
esperar "no_ascii --rama fuera" 1 "fuera: src/x/ñ.py" "$CHECK" m.md --rama A
G checkout -q main; G branch -q -D feat

{ sec A <<<$'src/x/con espacio.py\nsrc/x/a.py\nsrc/x/b.py\nsrc/x/ig_dir/\nsrc/x/ñ.py\nsrc/y/'; } | mapa m.md
esperar "espacio_interno" 0 VACIO "$CHECK" m.md

{ sec A <<<$'nope/\nsrc/x/'; sec B <<<$'src/y/'; } | mapa m.md
OUT="$("$CHECK" m.md 2>&1)"
case "$OUT" in *"muerta: A: nope/"*) case "$OUT" in *"muerta: A: src/x/"*) fail "linea_muerta" "src/x/ marcada muerta: $OUT" ;; *) pass "linea_muerta" ;; esac ;; *) fail "linea_muerta" "$OUT" ;; esac
esperar "linea_muerta rc" 1 "muerta: A: nope/" "$CHECK" m.md

{ sec A <<<$'src/x/\nsrc/y/'; fuera <<<$'src/y/c.py'; } | mapa m.md
esperar "en_seccion_y_fuera" 1 "duplicado: src/y/c.py en A y fuera" "$CHECK" m.md

nuevo_repo
{ sec A <<<$'src/x/'; } | mapa m.md
esperar "huerfano" 1 "huerfano: src/y/c.py" "$CHECK" m.md
{ sec A <<<$'src/x/'; fuera <<<$'src/y/'; } | mapa m.md
esperar "huerfano_en_fuera" 0 VACIO "$CHECK" m.md

# solo índice local: fichero commiteado en local y no en origin/main
echo l > src/y/local.py; G add -A; G commit -q -m local
{ sec A <<<$'src/x/'; sec B <<<$'src/y/c.py'; } | mapa m.md
esperar "solo_indice_local" 0 VACIO "$CHECK" m.md

# solo en origin/main y no en local
nuevo_repo
echo o > src/y/o.py; G add -A; G commit -q -m o; git update-ref refs/remotes/origin/main HEAD
OLD="$(git rev-parse HEAD~1)"; git reset -q --hard "$OLD"
{ sec A <<<$'src/x/'; sec B <<<$'src/y/c.py'; } | mapa m.md
esperar "solo_en_origin" 1 "huerfano: src/y/o.py" "$CHECK" m.md
esperar "base_explicita" 0 VACIO "$CHECK" m.md --base "$OLD"

# base master
nuevo_repo
git update-ref -d refs/remotes/origin/main; git update-ref refs/remotes/origin/master HEAD
{ sec A <<<$'src/x/'; sec B <<<$'src/y/'; } | mapa m.md
esperar "base_master" 0 VACIO "$CHECK" m.md

git update-ref -d refs/remotes/origin/master
esperar "sin_base" 2 - "$CHECK" m.md

# ilegible
nuevo_repo
ok() { sec A <<<$'src/x/'; sec B <<<$'src/y/'; }
printf '# Mapa\n\nMedido: abc1234 2026-12-21\n\nnada\n' > m.md
esperar "ilegible sin bloques" 2 - "$CHECK" m.md
{ sec A <<<$':(exclude)src/x/a.py'; sec B <<<$'src/y/'; } | mapa m.md
esperar "ilegible solo exclude" 2 - "$CHECK" m.md
{ sec A <<<$'src/x/ '; sec B <<<$'src/y/'; } | mapa m.md
esperar "ilegible espacio final" 2 - "$CHECK" m.md
{ sec A <<<$'src/x/\r'; sec B <<<$'src/y/'; } | mapa m.md
esperar "ilegible CR final" 2 - "$CHECK" m.md
{ sec A <<<$'src/x/\t'; sec B <<<$'src/y/'; } | mapa m.md
esperar "ilegible tab final" 2 - "$CHECK" m.md
for bad in 'Fuentes web' 'A - x' 'A/1' 'A&B'; do
  { sec "$bad" <<<$'src/x/'; sec B <<<$'src/y/'; } | mapa m.md
  esperar "ilegible id invalido ($bad)" 2 - "$CHECK" m.md
  case "$("$CHECK" m.md 2>&1 >/dev/null)" in *"$bad"*) pass "id invalido nombra el id ($bad)" ;; *) fail "id invalido nombra el id ($bad)" "stderr sin el id" ;; esac
done
ok > m.md
esperar "ilegible sin Medido" 2 - "$CHECK" m.md
{ sec A <<<$'src/x/'; sec A <<<$'src/y/'; } | mapa m.md
esperar "ilegible id duplicado" 2 - "$CHECK" m.md
esperar "mapa inexistente" 2 - "$CHECK" no-existe.md

# --rama
nuevo_repo
echo b2 > src/y/c2.py
{ sec A <<<$'src/x/'; sec B <<<$'src/y/'; } | mapa m.md
G add -A; G commit -q -m c2; git update-ref refs/remotes/origin/main HEAD
esperar "rama_id_desconocido" 2 - "$CHECK" m.md --rama Z

G checkout -q -b dentro
echo n >> src/x/a.py; G commit -qam dentro
# origin/main avanza con un fichero de B
G checkout -q main; echo m >> src/y/c.py; G commit -qam avanza; git update-ref refs/remotes/origin/main HEAD
G checkout -q dentro
esperar "rama_dentro" 0 VACIO "$CHECK" m.md --rama A

G checkout -q main; G checkout -q -b fuera
echo f >> src/y/c.py; G commit -qam fuera
esperar "rama_fuera" 1 "fuera: src/y/c.py" "$CHECK" m.md --rama A

G checkout -q main; G checkout -q -b mv
G mv src/y/c.py src/x/c.py; G commit -qm mv
esperar "rama_mv" 1 "fuera: src/y/c.py" "$CHECK" m.md --rama A

G checkout -q main; G checkout -q -b fab
echo n >> src/x/a.py; mkdir .fabrica; echo n > .fabrica/notas.md; G add -A; G commit -qm fab
esperar "rama_fabrica permitido" 0 VACIO "$CHECK" m.md --rama A
mkdir -p .github src/.fabrica; echo y > .github/x.yml; echo y > src/.fabrica/x; G add -A; G commit -qm mas
OUT="$("$CHECK" m.md --rama A 2>&1)"; RC=$?
if [ "$RC" -eq 1 ] && [[ "$OUT" == *"fuera: .github/x.yml"* ]] && [[ "$OUT" == *"fuera: src/.fabrica/x"* ]]; then
  pass "rama_fabrica solo .fabrica/ de la raíz"
else fail "rama_fabrica solo .fabrica/ de la raíz" "rc=$RC out=$OUT"; fi

G checkout -q main; G checkout -q -b sc
echo n >> src/x/a.py; G commit -qam sc
echo sucio >> src/y/c.py
esperar "rama_sin_commitear" 0 VACIO "$CHECK" m.md --rama A
G checkout -q -- src/y/c.py 2>/dev/null

G checkout -q --orphan huerfana; G rm -rqf . >/dev/null 2>&1
echo h > h.txt; G add h.txt; G commit -qm solo
esperar "rama_sin_merge_base" 2 - "$CHECK" m.md --rama A

echo "---"; echo "$PASS pass, $FAIL fail"
[ "$FAIL" -eq 0 ]
