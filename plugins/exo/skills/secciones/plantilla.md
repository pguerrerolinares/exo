# Plantilla del mapa

Fichero por defecto: `docs/fabrica/secciones.md`. Sustituye lo que va entre
`<>`. Todo lo que no sea un bloque ` ```pathspec ` o la línea `Medido:` es
para humanos; el script solo lee esos dos.

`````markdown
# Secciones del código para fábricas en paralelo

Medido: <sha7 de origin/<principal>> <AAAA-MM-DD>

Criterio de mejora: <literal de la KB> (fuente: <permalink o «lista por
defecto: sin KB»>).

| Id | Sección | Ola | Recursos | Líneas (código + tests) |
|---|---|---|---|---|
| A1 | <nombre> | 1 | <lock de build, bd-test, emulador, puertos o —> | <3-6 k + tests> |

## Ola 1

### A1 — <nombre>

Ola: 1 · Recursos: <…>

Pistas (no son tareas): <ficheros más grandes, posible código muerto>

```pathspec
<dir o fichero>/
:(exclude)<lo que es de otra sección>
<tests de esa sección>/
```

## Ola 2

### N1 — <núcleo, esquema, contratos, shell, CI, dependencias>

Ola: 2 · Recursos: <…>

```pathspec
<…>
```

## Fuera de toda sección, a propósito

```pathspec fuera
docs/fabrica/secciones.md
<lockfiles, binarios, generados>
```

## Reglas (todas las secciones)

1. Solo tus ficheros. Si el arreglo pide otro, issue enlazada en el PR.
2. Contratos congelados en la ola 1: API pública, esquema (sin
   migraciones), firmas que importa otra sección, sin dependencias nuevas.
   Tocarlos es un Ruling arriba en el PR.
3. Mismo comportamiento: goldens y snapshots no cambian.
4. Bugs fuera de alcance: issue de GitHub (busca duplicadas), enlazada.
5. Commit: declara qué no viste correr.
6. Rama `fabrica/simplifica-<id>-<sha7>`; antes del PR,
   `secciones-check <mapa> --rama <id>` sale 0, con la ruta absoluta que
   trae el prompt de la sección.
7. Optimizar se mide: sin cifra de antes y después es simplificación.
`````

El ejemplo falla (exit 1 o 2) mientras queden placeholders `<…>` o falte un
`Medido:` real.

## Semántica de los pathspecs (medida con git 2.43)

- Una pathspec de git por línea; `#` comenta; línea vacía se ignora. Sin
  espacios ni CR al final: casaría cero ficheros y el script sale 2.
- Sin `:(glob)`, `*` casa también `/`: `src/x/modulo*` casa
  `src/x/modulo.py` y `src/x/modulo_dir/…`. Sirve para «el módulo y
  su carpeta». Con `:(glob)` no cruza directorios.
- `:(exclude)` (o `:!`, `:^`) quita de lo positivo; un bloque necesita al
  menos una línea positiva, si no el script sale 2.
- El id es lo que va tras `### ` hasta ` — ` (raya con espacios). Formato
  `^[A-Za-z0-9][A-Za-z0-9_-]*$` (sin espacios ni `/`): va tal cual, con su
  mayúscula, en el nombre de la rama. Si no casa, el script sale 2.
- Cada línea positiva de una sección tiene que casar algo: una muerta junto
  a otra viva pasaría en silencio, así que el script la marca (`muerta:`).
  En `fuera` no se comprueba, porque el propio mapa aún no está en origin.
- El propio mapa es un fichero del repo. Ponlo en `fuera` (como arriba) o
  en una sección; si no, sale `huerfano:`.
- `Medido: <sha7> <fecha>` es obligatorio; el `sha7` entra en el nombre de
  la rama, para que un PR mergeado de una campaña anterior no dé la sección
  por hecha.

## Criterio de mejora

Sale de la KB al generar el mapa (`exo search` y notas `core`), literal y
con su fuente. Sin KB, esta lista por defecto, avisada en el mapa:

- Least power: datos > declarativo > código.
- Worse is better: la implementación más corta que cubre el caso; fuera
  capas con un solo usuario.
- Estándar del stack antes que a mano; lo que quede a mano, con su porqué.
- Borrar sin apego: código muerto, flags apagados, scripts de un solo uso.
  Ante la duda, `git log` y `grep`.
- Optimizar se mide: sin cifra de antes y después, es simplificación.
