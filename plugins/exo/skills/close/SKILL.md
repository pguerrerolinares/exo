---
name: close
description: Cierra la sesión cuando el usuario lo pide — «cerramos sesión», «limpia, documenta y archiva», «cierra y archiva». Inventario, documentar, issues, limpiar lo propio ya mergeado, informe y archivar, siempre en ese orden. Solo a petición suya, nunca porque la tarea haya acabado. Para guardar lo aprendido sin cerrar, exo:document; para archivar las sesiones de una tanda que coordinas, exo:coordinate.
---

# close

Los pasos van en orden: se documenta antes de limpiar, por si la prueba está
en lo que se borra, y archivar corta la conversación.

## 1. Inventario, sin tocar nada

- Tareas en segundo plano, procesos sueltos y sesiones hijas.
- PR abiertos, worktrees y ramas propios.
- Cambios sin commitear o sin subir, y lo que no se comprobó.

**Propio** es lo que creó una orden de esta sesión que puedas señalar. Si no
puedes, es ajeno: se lista y no se toca.

Una rama que parece pendiente puede haber entrado ya. Tras `git fetch`, mira
`git cherry origin/<principal> <rama>`: sin ningún `+`, entró (no ve los commits
de merge: si la rama los tiene, compara el diff). Con squash da `+`; lo confirma
`gh pr list --head <rama> --base <principal> --state merged --json
number,headRefOid` si el sha es la punta de la rama.

Procesos sueltos, solo en Linux:
`grep -lzx "CLAUDE_CODE_SESSION_ID=$CLAUDE_CODE_SESSION_ID" /proc/[0-9]*/environ`.
Descarta los servidores MCP y tu propia shell. Nunca imprimas el entorno. En
otro sistema, o con esa variable vacía, di que no lo miraste.

## 2. Documenta

`exo:document`, con los pendientes: qué falta, dónde está (ruta absoluta,
rama, PR) y cómo comprobarlo. De un `.env` o similar, la ruta, nunca el
contenido.

## 3. Issues

Solo por algo que falló o se repitió en la sesión, con su prueba y tras buscar
duplicadas. Cero es un resultado válido. Las que abrió `exo:document` al
encaminar una lección siguen su propio criterio: no las filtres ni las repitas.

## 4. Limpia

Solo lo propio, mergeado y sin nada pendiente. Comprueba en una orden, lee el
resultado y borra en otra, desde el checkout principal: `git worktree remove`
y `git branch -d`. Nunca `--force`, `-D` ni `rm -rf` sobre un worktree.

Git no te protege: `worktree remove` borra sin avisar ficheros ignorados y
worktrees con commits sin subir o procesos dentro, y `branch -d` acepta una
rama sin mergear si está en su upstream. No borres un worktree con:

- cambios o commits sin subir;
- ignorados que no se regeneran (`git status --short --ignored -unormal`), como
  un `.env` o una base de datos;
- procesos que lo usen, también de otras sesiones. Corre las dos: `lsof +D
  <ruta>` (cwd y ficheros abiertos; cuenta la salida, no el exit code) y `ps -ww
  -eo pid,args | grep -F <nombre-del-worktree>` (un `.venv/bin/python`, que
  `lsof` no ve; descarta tu propio `grep` y tu shell). Sin `lsof`, di que no lo
  miraste y no lo borres.

El worktree donde corre la sesión no lo borres tú. Si git rechaza un borrado
(`branch -d` lo hace tras un squash o un rebase), sigue. Lo que no borres se
lista con su motivo.

## 5. Informe y archiva

Primero el informe completo, con rutas absolutas: guardado, borrado y
pendiente. Archivar esta sesión es la última llamada; la herramienta
(`archive_session`) puede estar entre las diferidas: búscala.

**No archives, y di por qué, si:**

- hay algo en marcha que produce resultado, hijas incluidas (una simple espera
  tuya se para y se anota);
- un pendiente no quedó en la KB ni en una issue, por ejemplo porque falló el
  commit de la KB. Si surgió al limpiar, anótalo antes;
- un worktree que se archiva con ella (el de la sesión, salvo en WSL; el de una
  hija; una carpeta extra) tiene ignorados que no se regeneran, o
  ficheros sin versionar con su PR ya mergeado. Archivar puede borrarlos:
  nómbralos y pide al usuario que los guarde o confirme que se pueden perder.
  Con eso resuelto, archiva.

El resto de cambios sin commitear, anotados con su ruta, no frenan.

Sin herramienta para archivar (CLI, Codex), haz el resto y avísalo. Si la app se
niega (sesión fijada o abierta en pantalla), di el motivo y para: ni desfijes ni
reintentes.
