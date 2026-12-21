# Movimiento `mapa`

Dejar en el repo un mapa de secciones que `secciones-check` da por limpio.
Formato en `plantilla.md`. Decide tú los cortes y dilo; esto no pide firma
por sección.

1. **Medir sobre origin.** `git fetch` y todo sobre `origin/<principal>`,
   nunca sobre la rama local: puede ir cientos de commits por detrás. Si la
   local va por detrás, mide igual sobre origin y avísalo en el mapa.
2. **Tamaño y acoplamiento.** Líneas de código y de tests por área, e
   imports cruzados entre paquetes. Secciones de 3-6 k líneas de código,
   orientativo: parte por cohesión, no por tamaño.
3. **Olas.** Lo que casi todo el mundo importa (núcleo, modelos y esquema,
   contratos compartidos, shell de la app, CI, dependencias) va a la ola 2,
   en secciones que no se pisan entre sí. El resto, ola 1: tocar lo
   compartido en paralelo es conflicto seguro.
4. **Recursos compartidos** por sección (lock de build, BD de test,
   emulador, puertos): `lanzar` no debe vender paralelismo que no hay.
5. **Ramas en curso.** `gh pr list` y las ramas con commits sobre
   `origin/<principal>`, cruzados con los pathspecs de cada sección. Lo que
   choque se anota en la sección; no se resuelve aquí.
6. **Criterio de mejora.** `exo search --limit 5 "<principios de código>"`
   y las notas `core`; cópialo literal en el mapa con su fuente. Sin KB (el
   engine no responde), la lista por defecto de `plantilla.md`, y el mapa
   dice que es el defecto.
7. **Reglas de frontera.** Las de `plantilla.md`, tal cual.
8. **Pistas de partida.** Ficheros más grandes y código posiblemente
   muerto, marcados como pistas, no tareas.
9. **Escribir, verificar, PR.** Las fábricas parten de `origin/<principal>`
   y no ven un mapa sin mergear, así que el mapa va por PR antes de lanzar.
   - Escribe el mapa (el propio fichero en `fuera`).
   - Corre `"$P"/scripts/secciones-check <mapa>`. Mide sobre origin, donde
     aún no está el mapa: es lo que verán las fábricas.
   - Rojo, `duplicado:`, `huerfano:` o `muerta:`: arregla los pathspecs
     y repite. Lo que queda fuera a propósito va al bloque `fuera`. Con el
     script en rojo no se commitea el mapa.
   - Limpio: commitéalo en una rama (ruta explícita, no `git add -A`),
     repite con `--base HEAD` (mide con el mapa dentro, como quedará tras
     el merge) y abre el PR.
   - Tras el merge, `lanzar`.

Si `gh` no está, el PR lo abre el usuario; el mapa no se da por listo hasta
que esté mergeado.
