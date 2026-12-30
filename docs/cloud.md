# exo en sesiones cloud de Claude Code

Un contenedor cloud es efímero: arranca de un clon fresco y desaparece. Aquí exo
va sin modelo de embeddings (índice solo de texto) y sin captura automática; lo que
merece quedarse lo escribe `/document`, que hace push a la rama de la sesión.

## Montarlo

En claude.ai/code, en el entorno que uses con el repo de tu KB:

**Variables de entorno**

```
EXO_CAPTURA=0
```

**Red:** `github.com`, `raw.githubusercontent.com`, `objects.githubusercontent.com` y
`release-assets.githubusercontent.com`. HuggingFace no hace falta.

**Setup script** (cambia `KB` por la carpeta del repo de tu KB):

```bash
#!/usr/bin/env bash
KB=mi-kb
curl -fsSL https://raw.githubusercontent.com/pguerrerolinares/exo/main/install.sh | bash
claude plugin marketplace add pguerrerolinares/exo && claude plugin install exo@exo
[ -d "$KB" ] || { echo "setup-exo: no está $KB; sesión sin KB" >&2; exit 0; }
mkdir -p ~/.exo
cat > ~/.exo/config.toml <<TOML
schema_version = 1
[kb]
path = "$PWD/$KB"
name = "$KB"
[index]
db = "$HOME/.exo/index.db"
[embeddings]
enabled = false
model = "jinaai/jina-embeddings-v2-base-es"
dims = 768
min_similarity = 0.4
TOML
~/.local/bin/exo index || echo "setup-exo: exo index falló (rc=$?)" >&2
exit 0
```

Comprueba la primera sesión con `exo doctor`.

## Qué cambia respecto a local

- **Búsqueda.** `exo search` y `exo recall --query` sirven solo texto y lo avisan. El
  índice se refresca al parar, en segundos. Para una cadena exacta, `rg` sobre la KB:
  viene instalado y salta ocultos y lo ignorado por git. Por eso mismo no vale para
  comprobar secretos: eso es `exo secrets`.
- **Escritura.** `/document` llama a `plugins/exo/scripts/kb-nube.sh`: instala el gate
  de pre-commit, trae el historial completo (sin él el trinquete se abstiene) y sube
  la rama. Sin gate no hay push. Si se te olvida `/document`, el porqué de esa sesión
  se pierde.
- **Llegada a la rama principal.** Las ramas `claude/*` las mergea `/distill`, que
  avisa si alguna pasa de 14 días.
- **Captura apagada.** Escribe tras media hora ociosa o al cerrar la sesión, y la VM se
  pausa a los pocos minutos: a menudo no llegaría.

## Protege la rama principal

El proxy de git de la plataforma
[no limita a qué ramas se hace push](https://code.claude.com/docs/en/cloud-environments.md).
`kb-nube.sh` se niega a subir a la principal, pero eso no frena un `git push` a mano:
para garantizarlo hace falta una regla de protección de rama en GitHub.

No configures tu email de git en el entorno: la plataforma firma los commits como
`noreply@anthropic.com` y da por no verificables los de otro autor. exo solo lo usa
para la captura.
