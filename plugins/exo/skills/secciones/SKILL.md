---
name: secciones
description: Parte un repo en secciones disjuntas (mapa de pathspecs de git, verificado por script) para correr varias sesiones de exo:fabrica en paralelo sin que se pisen ficheros, y lanza la ola siguiente de ese mapa. Usa cuando el usuario pide agrupar el código por secciones, repartir un repo entre fábricas, simplificar u optimizar un repo entero en paralelo, o lanzar la siguiente ola de un mapa de secciones.
---

# secciones

Para simplificar u optimizar un repo con varias fábricas a la vez. El
reparto vive en un fichero del repo (`docs/fabrica/secciones.md` por
defecto) con pathspecs de git por sección; `secciones-check` lo verifica
(sin ficheros en dos secciones, sin huérfanos) y cada fábrica lo vuelve a
correr antes de abrir su PR: el diff no sale de su sección.

Alcance: campañas de simplificación y optimización. Otras campañas, y los
arreglos que cruzan secciones (van a issue), quedan fuera.

## Script

`P` = directorio base de este skill (el que te dio el harness al cargarlo;
no lo saques de un `ls` sobre la caché de plugins).

```
"$P"/scripts/secciones-check <mapa> [--base <ref>]
"$P"/scripts/secciones-check <mapa> --rama <id> [--base <ref>]
```

Exit 0 limpio, 1 incumplimiento, 2 no puede leer (mapa ilegible, sin base,
git falló). Sin `--base`, mide sobre `origin/HEAD`, `origin/main` u
`origin/master`, el primero que exista. Imprime `duplicado:`, `huerfano:`,
`muerta:` (pathspec que no casa nada) o `fuera:` (con `--rama`).

## Elige movimiento

- **`mapa`**: no hay mapa, o el árbol cambió de forma. Lee `mapa.md`; el
  formato está en `plantilla.md`.
- **`lanzar`**: hay un mapa mergeado y se quiere la siguiente ola. Lee
  `lanzar.md`.

Sin mapa en `origin/<principal>`, `lanzar` no existe: empieza por `mapa`.
Dilo en una línea al elegir.
