# exo en sesiones cloud de Claude Code

Un contenedor cloud es efímero: arranca de un clon fresco y desaparece. Aquí exo
va sin modelo de embeddings (índice solo de texto) y sin captura automática; lo que
merece quedarse lo escribe `/document`, que hace push a la rama de la sesión.

## Montarlo

**Plugin:** añade el marketplace `pguerrerolinares/exo` y el plugin `exo` a tu cuenta en
[claude.ai/customize/plugins](https://claude.ai/customize/plugins), que es la
[vía documentada](https://code.claude.com/docs/en/plugins/install.md#install-a-plugin)
para sesiones cloud. Lo instalado en tu máquina no llega.

Lo demás va en claude.ai/code, en el entorno que uses con el repo de tu KB:

**Variables de entorno**

```
EXO_CAPTURA=0
```

**Red:** `github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com` y
`release-assets.githubusercontent.com`. HuggingFace no hace falta.

**Setup script** (cambia `KB` por la carpeta del repo de tu KB y `ORIGEN` por su URL):

```bash
#!/usr/bin/env bash
KB=mi-kb
ORIGEN=https://github.com/tu-usuario/mi-kb
curl -fsSL https://raw.githubusercontent.com/pguerrerolinares/exo/main/install.sh | bash
# Una sesión lanzada desde la CLI trae la KB en otra carpeta y sin remoto.
[ -d "$KB" ] || for d in */; do [ -f "${d}core/core-index.md" ] && KB="${d%/}" && break; done
[ -d "$KB" ] || { echo "setup-exo: no hay KB entre los repos; sesión sin KB" >&2; exit 0; }
git -C "$KB" remote get-url origin >/dev/null 2>&1 || git -C "$KB" remote add origin "$ORIGEN"
mkdir -p ~/.exo
cat > ~/.exo/config.toml <<TOML
schema_version = 1
[kb]
path = "$PWD/$KB"
name = "mi-kb"
[index]
db = "$HOME/.exo/index.db"
[embeddings]
enabled = false
model = "jinaai/jina-embeddings-v2-base-es"
dims = 768
min_similarity = 0.4
TOML
~/.local/bin/exo index || echo "setup-exo: exo index falló (rc=$?)" >&2
mkdir -p ~/.claude
cat >> ~/.claude/CLAUDE.md <<'MD'
Antes de la primera consulta a la KB en esta sesión, corre `~/.local/bin/exo index`
(segundos): el índice puede venir de una sesión anterior.
Si `/document` no puede subir la KB porque su repo no está en la sesión, adjunta
tu-usuario/mi-kb con permiso de push y repite; no clones otra copia.
MD
exit 0
```

Una sesión abierta desde claude.ai/code clona la KB en una carpeta con el nombre del repo
y con su remoto. Una lanzada desde la CLI la trajo como `repo` y sin `origin` (visto el
2026-12-30): el script salía sin configurar nada. Por eso busca la KB también por
`core/core-index.md` y le pone el remoto. `name` va escrito a mano porque es el prefijo de
los permalinks y no debe seguir al nombre de la carpeta. En esa sesión el repo de la KB no
venía adjunto; sin probar: si el push pasa con solo adjuntarlo.

El setup script no corre en cada sesión: la plataforma
[guarda el disco resultante](https://code.claude.com/docs/en/cloud-environments.md#environment-caching)
unos dos días y lo reutiliza. Sin refrescarlo, `exo search` no vería las notas más nuevas
hasta la primera parada. Por eso el script deja esa instrucción en `~/.claude/CLAUDE.md`:
es una petición al agente, no una garantía. Un hook `SessionStart` en el repo no sirve
aquí, porque las sesiones con varios repos no cargan los hooks de ninguno.

Comprueba la primera sesión con `exo doctor`: el único aviso propio de la nube es el gate
de pre-commit, que instala `/document`. Probado en una sesión cloud real el 2026-12-30: el
plugin de la cuenta carga skills y hooks, y el mapa de la KB llega al arrancar.

## Qué cambia respecto a local

- **Búsqueda.** `exo search` y `exo recall --query` sirven solo texto y lo avisan. El
  índice se refresca al parar, en segundos. Para una cadena exacta, `rg` sobre la KB:
  viene instalado y salta ocultos y lo ignorado por git. Por eso mismo no vale para
  comprobar secretos: eso es `exo secrets`.
- **Escritura.** `/document` llama a `plugins/exo/scripts/kb-nube.sh`: instala el gate
  de pre-commit, trae el historial completo (sin él el trinquete se abstiene) y sube
  la rama. Sin gate no hay push, y si algo queda sin commitear o no hay commits nuevos
  sale con error en vez de darlo por subido. Si se te olvida `/document`, el porqué de esa sesión
  se pierde.
- **Llegada a la rama principal.** Las ramas `claude/*` las mergea `/distill`, que
  avisa si alguna pasa de 14 días.
- **Captura apagada.** Escribe tras media hora ociosa o al cerrar la sesión, y la VM se
  pausa a los pocos minutos: a menudo no llegaría.

## Que nada suba a la rama principal

El proxy de git de la plataforma
[no limita a qué ramas se hace push](https://code.claude.com/docs/en/cloud-environments.md).
`kb-nube.sh` se niega a subir a la principal e instala un `pre-push` que frena un
`git push` a mano. Son redes contra despistes, no una barrera: el hook existe solo desde
que `/document` prepara la KB, y `--no-verify` se lo salta.

Una regla de protección de rama en GitHub tampoco lo garantiza si trabajas tú solo: la
sesión sube con tu usuario, así que eximirte a ti la exime a ella, y no eximir a nadie
te obliga a pasar tus propias subidas por un PR. En repos privados pide GitHub Pro.

No configures tu email de git en el entorno: la plataforma firma los commits como
`noreply@anthropic.com` y da por no verificables los de otro autor. exo solo lo usa
para la captura.
