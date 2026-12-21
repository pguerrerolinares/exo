# Movimiento `lanzar`

Lanza una sesión de `exo:fabrica` por sección de la ola actual. No guarda
estado propio: el estado es `gh pr list`. Re-entrante: volver a invocarlo
relanza solo lo que no tiene PR.

1. `git fetch`. Lee el mapa de la base remota, no del checkout local, que
   puede ir por detrás: `git show origin/<principal>:<mapa>`. Anota su
   `Medido: <sha7>`. Por sección:
   `gh pr list --state all --head fabrica/simplifica-<id>-<sha7>` (casa la
   rama exacta): abierto, mergeado o sin PR. Sin `gh`, no puedes saber el
   estado: dilo y salta al host 4 (imprimir prompts).
2. **Ola actual** = la menor con secciones sin PR mergeado. Si la ola 1
   tiene un PR sin mergear, la ola 2 no se lanza: dilo y para.
3. Lanza solo las secciones de la ola actual **sin PR** (abierto o
   mergeado cuenta como lanzado).
4. **Primera pasada de un mapa: piloto.** Es la primera si ninguna rama
   `fabrica/simplifica-*-<sha7>` de este mapa tiene PR
   (`gh pr list --state all`). Dos secciones sin recursos
   compartidos (campo `Recursos`). Las demás, en la pasada siguiente, tras
   ver los dos PRs con transcripts de reviewer y evaluador.
5. **Host**, el primero disponible:
   1. `start_session` (app de escritorio): una sesión por sección, worktree
      propio. No se sabe de qué base parte: el prompt hace que la sesión lo
      compruebe (`git merge-base --is-ancestor origin/<principal> HEAD`) y,
      si no, rebase sobre `origin/<principal>` antes de empezar.
   2. En background, una por sección:
      `claude -p -w fabrica-simplifica-<id> --permission-mode auto "<prompt>"`
      El worktree sale de `origin/<principal>` en `.claude/worktrees/<n>`
      con rama `worktree-<n>`; la fábrica la renombra a la de abajo.
   3. `codex exec -C <worktree> -s workspace-write "<prompt>"`, con el
      worktree creado antes desde `origin/<principal>`.
   4. Ninguno: imprime los prompts.
6. **Prompt por sección**, en lenguaje natural, nunca un slash (no está
   verificado que se expanda en `-p`):

   > Usa el skill exo:fabrica para la sección `<id>` de `<mapa>`. Tu
   > rama parte de `origin/<principal>`: tras `git fetch`, si
   > `git merge-base --is-ancestor origin/<principal> HEAD` falla, haz
   > `git rebase origin/<principal>` antes de tocar nada. Rama `fabrica/simplifica-<id>-<sha7>`; si naciste en otra,
   > renómbrala con `git branch -m`. Recursos compartidos: `<…>`.
   > Antes de abrir el PR, corre `"<ruta absoluta del script secciones-check>"
   > <mapa> --rama <id>`; tiene que salir 0. Si esa ruta no existe, para
   > antes del PR y avisa; no abras el PR sin el check.

   Resuelve `"$P"/scripts/secciones-check` a ruta absoluta y escríbela
   literal en el prompt: la sesión headless no tiene `P` ni el script en
   el `PATH`, solo el prompt. La ruta de la caché lleva la versión del
   plugin y puede desaparecer si se actualiza: de ahí el aviso.

7. Al terminar, lista los worktrees que `claude -w` deja `locked`
   (`git worktree list`); no los borres.

## Por qué `--permission-mode auto`

En headless mantiene el clasificador y los guards sin parar la sesión.
`acceptEdits` se para en el primer Bash nuevo y `dontAsk` deniega lo no
preautorizado. Si está mal, una sesión ejecuta de más dentro de su
worktree; se cambia con un flag.

## Cuándo no basta

Este camino es el simple. Se complica (workflow que despliega las
fábricas) si en una ola ≥3 de 12 sesiones mueren sin PR, o alguna cierra
sin transcripts de reviewer y evaluador. Si un PR de sección mergeado trae
ficheros fuera de sus pathspecs, el formato del mapa no basta: revísalo. Si
en el piloto `claude -p` no carga el skill de fábrica, usa `start_session`
o imprime los prompts.
