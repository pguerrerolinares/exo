#!/usr/bin/env bash
# shellcheck disable=SC2329,SC2034,SC2015,SC2143,SC2010 # guion del evaluador de fábrica: funciones y variables usadas por nombre desde comun.sh
# E8 — mensaje final de 500 líneas con markdown y wikilinks, más payloads basura.
. "$(dirname "$0")/comun.sh"
entorno 1
sH=$(uuidgen)
MSG="$(for i in $(seq 1 497); do echo "línea $i del informe final con detalle"; done | sed -e '3i ## Resumen' -e '10i # Título' -e '20i Ver [[nota-inexistente]] para más contexto')"
echo "mensaje: $(wc -l <<<"$MSG") líneas"
ev_start "$sH"; ev_edit "$sH" "$T/repo/src/a.txt"; ev_stop "$sH" "$MSG"
printf 'esto no es json' | exo hook claude Stop >"$T/b1.out" 2>"$T/b1.err"; RB1=$?
printf '{}' | exo hook claude SessionEnd >"$T/b2.out" 2>"$T/b2.err"; RB2=$?
echo "basura: Stop rc=$RB1 · SessionEnd rc=$RB2"
ev_end "$sH"
espera_asentada 15 "$sH"
F="$(BANDEJA)"; E="$(entrada_de "$sH")"; NL=$(grep -c . <<<"$E")
echo "----- entrada de sH ($NL líneas no vacías)"; echo "$E"
comprueba "payload basura a Stop sale con 0" test "$RB1" -eq 0
comprueba "payload {} a SessionEnd sale con 0" test "$RB2" -eq 0
comprueba "una sola cabecera ## para sH" test "$(cabeceras_de "$sH")" -eq 1
comprueba "la entrada de sH tiene ≤15 líneas no vacías" test "$NL" -le 15
comprueba "ninguna línea '## Resumen' en la bandeja" test "$(veces "^## Resumen" "$F")" -eq 0
comprueba "0 apariciones de [[nota-inexistente]]" test "$(veces "\[\[nota-inexistente\]\]" "$F")" -eq 0
fin
