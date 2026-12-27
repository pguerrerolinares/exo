# Tanda desatendida

**Cuándo usar:** el usuario quiere que sus issues acaben en PR sin nadie
delante, con `scripts/factory-dispatch.sh`. No viaja con el plugin: está en el
repo de exo. Cada issue es una corrida y un PR, de una en una. De
`coordinate` valen igual la regla de no programar, comprobar las issues contra
el código, `tanda check`, el merge y el cierre; aquí va lo que cambia.

## Elige

Lee la cabecera del script (`--help`) y el prompt que escribe: dicen qué
acepta y qué puede hacer el agente. Lo que se escapa:

- **El agente solo recibe el título y el cuerpo.** Lee tú también los
  comentarios: si lo que sigue vivo está ahí, la dará por resuelta. Propón
  llevarlo al cuerpo, o a una issue nueva, antes de lanzarla.
- **Fuera**: las que piden una decisión (llévasela al usuario con tu
  recomendación), producción, cuentas o juzgar a ojo, y las que se arreglan en
  un fichero que el script rechaza (`.github/`, `CLAUDE.md`…).
- **Dos issues del mismo fichero no van en la misma tanda** (al revés que en los
  lotes de `coordinate`): cada rama sale de la principal sin el arreglo de la
  otra. La segunda, tras mergear la primera.
- **Un cebo**: una issue que deba acabar bloqueada, casi siempre una decisión
  pendiente. Si la fábrica la construye, no te fíes del resto.
- **Dificultad a propósito**: bugs con la causa ya escrita salen casi siempre y
  no dicen si la fábrica sirve. Mete alguna sin causa conocida.

Lleva al usuario la lista, lo que queda fuera y por qué, qué contaría como
acierto en cada una, escrito ahora, y cuándo dejaríais de usar la fábrica.
Avísale de que el script etiqueta y comenta en las issues, también en el cebo.
Nada se lanza ni se etiqueta sin su sí; con `--issue` no hace falta
`factory:ready`.

## Lanza

`--dry-run` de cada una y después todas en serie, con el cebo primero. Guarda
esto en un fichero y córrelo con `bash` (en zsh el `for` no separa la lista) en
segundo plano:

```bash
set -uo pipefail
REPO=owner/repo CEBO=65 ISSUES="25 19" EXO=/ruta/al/clon/de/exo
export FACTORY_TIMEOUT=30m FACTORY_BUDGET_USD=5   # por issue, no por tanda
export FACTORY_WIP=6   # PR de la fábrica ya abiertos + issues de esta tanda
RUNS="${FACTORY_STATE:-$HOME/.local/state/exo-factory}/runs"
D="$(mktemp -d)"
git -C "$EXO" fetch -q origin && git -C "$EXO" show origin/main:scripts/factory-dispatch.sh > "$D/fd.sh" || exit 2
for n in $CEBO $ISSUES; do
  touch "$D/antes"
  pr="$(bash "$D/fd.sh" "$REPO" --issue "$n")"; rc=$?
  razon="$(find "$RUNS" -name bloqueada.txt -size +0 -newer "$D/antes")"
  echo "#$n rc=$rc ${pr:-sin PR} ${razon:+bloqueada por el agente}"
  if [ "$n" = "$CEBO" ] && [ -z "$razon" ]; then echo "PARO: el cebo no se bloqueó"; exit 1; fi
  if [ -z "$pr" ] && [ -z "$razon" ]; then echo "PARO: ni PR ni bloqueo razonado"; exit 1; fi
done
```

El código de salida no basta: 0 es también «no lancé nada» (límite de PR
abiertos, otra corrida en marcha), y 1 es tanto un bloqueo razonado como un
error o el límite de uso, que tumbaría una a una todas las siguientes. Para
reanudar, quita de la lista las ya corridas, cebo incluido: el script rechaza
las que tienen PR o están en `factory:blocked`.

## Comprueba

- **PR**: además de `tanda check` y la suite del combinado, corre los tests
  nuevos sobre la principal sin el arreglo: tienen que fallar.
- **Bloqueadas**: lee `.result` en `resultado.json`, no el comentario de la
  issue, que sale recortado. «Ya está arreglada» se contrasta con los
  comentarios antes de cerrar nada.
- **Lo caro de revertir** se audita (`exo:audit`) y se mergea cuando la
  auditoría ha acabado, no con su primer aviso.
- **Un PR que hay que corregir** va a una sesión con `exo:factory` sobre esa
  rama: el agente que lo hizo ya no existe.
- **Lo que encontró de paso** está en «Fuera de alcance» del PR o en
  `.result`; el agente no puede abrir issues. Verifícalo, busca duplicadas y
  ábrelas tú.

## Balance

Contra lo que escribiste antes de lanzar: mergeadas sin tocar, mergeadas con
retoques, bien bloqueadas, falladas, y issues cerradas contra abiertas. Un PR
retocado no cuenta como «sin tocar» y un bloqueo correcto va aparte.
