---
name: close
description: Cierra la sesión cuando el usuario lo pide — «cerramos sesión», «limpia, documenta y archiva», «cierra y archiva». Inventario, documentar, issues, limpiar lo propio ya mergeado, informe y archivar, siempre en ese orden. Solo a petición suya, nunca porque la tarea haya acabado. Para guardar lo aprendido sin cerrar, exo:document; para archivar las sesiones de una tanda que coordinas, exo:coordinate.
---

# close

Los pasos van en orden: se documenta antes de limpiar, por si la prueba está
en lo que se borra, y archivar corta la conversación.

## 1. Inventario, sin tocar nada

- Tareas en segundo plano, procesos sueltos y sesiones hijas.
- PR abiertos, worktrees, ramas, contenedores y temporales propios.
- Cambios sin commitear o sin subir, y lo que no se comprobó.

**Propio** es lo que creó una orden de esta sesión que puedas señalar. Si no
puedes, es ajeno: se lista y no se toca.

Una rama que parece pendiente puede haber entrado ya. Tras `git fetch`, mira
`git cherry origin/<principal> <rama>`: ningún `+` es que entró. Con squash da
`+`: `gh pr list --head <rama> --state merged --json number,headRefOid` lo
confirma si el sha es la punta de la rama.

Procesos sueltos, solo en Linux:
`grep -lzx "CLAUDE_CODE_SESSION_ID=$CLAUDE_CODE_SESSION_ID" /proc/[0-9]*/environ`.
Descarta los servidores MCP y tu propia shell. Nunca imprimas el entorno. En
otro sistema, di que no lo miraste.

## 2. Documenta

`exo:document`, con los pendientes: qué falta, dónde está (ruta, rama, PR) y
cómo comprobarlo.

## 3. Issues

Solo por algo que falló o se repitió en la sesión, con su prueba y tras buscar
duplicadas. Cero es un resultado válido.

## 4. Limpia

Solo lo propio, mergeado y sin nada pendiente. Comprueba en una orden, lee el
resultado y borra en otra, desde el checkout principal: `git worktree remove`
y `git branch -d`. Nunca `--force`, `-D` ni `rm -rf` sobre un worktree.

Git no te protege: `worktree remove` borra sin avisar ficheros ignorados y
worktrees con commits sin subir o procesos dentro, y `branch -d` acepta una
rama sin mergear si está en su upstream. No borres un worktree con:

- cambios o commits sin subir;
- ignorados que no se regeneran (`git status --short --ignored`), como un
  `.env` o una base de datos;
- procesos que lo usen (en Linux, `ls -l /proc/[0-9]*/cwd`).

El worktree donde corre la sesión no lo borres tú. Si git rechaza un borrado
(`branch -d` lo hace tras un squash o un rebase), sigue. Lo que no borres se
lista con su motivo.

## 5. Informe y archiva

Primero el informe completo: guardado, borrado y pendiente. Archivar esta
sesión es la última llamada.

**No archives, y di por qué, si:**

- hay algo en marcha que produce resultado, hijas incluidas (una simple espera
  tuya se para y se anota);
- un pendiente no quedó en la KB ni en una issue, por ejemplo porque falló el
  commit de la KB. Si surgió al limpiar, anótalo antes;
- el worktree de la sesión, o el de una hija que se archiva con ella, tiene
  ignorados que no se regeneran: archivar puede borrarlos (en WSL, solo los de
  la hija).

Los cambios sin commitear, anotados con su ruta, no frenan; si hay ficheros sin
versionar y el PR ya está mergeado, avisa de que la app puede borrarlos.

Sin herramienta para archivar (CLI, Codex), haz el resto y avísalo. Si la app se
niega (sesión fijada o abierta en pantalla), di el motivo y para: ni desfijes ni
reintentes.
