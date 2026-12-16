# Review: gate de secretos (issue 281)

Ejecutado en `repo/` con HOME/XDG propios en `tmp/`: build, clippy `-D warnings`, `cargo test --locked` completo (verde), `test-kb-precommit.sh` (31 passed), y los escenarios de aceptación a mano con el binario (append con y sin `--json`, `--force`, marca, `--create`, `write new` con PEM, tarjeta, prosa, pre-commit real con `ñ`/raya, `commit -a`, deuda vieja con `--no-verify`, KB en subdirectorio, repo sin commits, renombre).

## Important

### 1. `sk-key` exige mayúscula o dígito: el brief no lo pide
- `engine/src/secretos.rs`, bucle de `PREFIJOS` en `escanea_linea` (condición `if *regla == "sk-key" && !…any(is_ascii_uppercase || is_ascii_digit)`).
- Entrada: `sk-` + 30 minúsculas (`sk-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa`) en un `write append`.
- Pasa: exit 0, la línea se escribe (comprobado). El brief dice que `sk-` + 20 o más de `[A-Za-z0-9_-]` da `sk-key`, y que solo `sk-learn` y `sk-` + 8 no. El filtro es un estrechamiento no pedido que deja pasar lo que la regla existe para parar si el valor (o un fixture de aceptación hecho a mano, como manda el brief) no lleva mayúscula ni dígito. Debería dar exit 3 con `sk-key`; `sk-learn-pipeline-with-grid-search` ya queda fuera por el largo/forma que el brief fija o, si se quiere ese filtro, hay que declararlo en el brief.

### 2. `ENGINE_MIN`, `--min` de los hooks y versión del engine suben a 0.19.0: el brief solo nombra el plugin 1.36.1 a 1.36.2
- `plugins/exo/ENGINE_MIN`, `plugins/exo/hooks/hooks.json`, `plugins/exo/hooks/codex.json`, `engine/Cargo.toml`/`Cargo.lock`, `scripts/test-versiones.sh`, README y docs.
- Efecto: con engine 0.18.x instalado, `exo hook claude SessionStart --min 0.19.0` declara el engine obsoleto y cae al fallback embebido, y `exo doctor` marca `plugin_compat`. Es justo el caso que el propio brief diseña como degradación suave («engine viejo → el commit pasa con un aviso»), y que `kb-precommit.sh` implementa. El comentario de `test-versiones.sh` dice que ENGINE_MIN «se sube solo con un cambio que lo exija de verdad»; aquí no lo exige. Debería subir solo la versión del plugin, o el brief tendría que nombrar el cutover.

## Minor

### 3. Variantes de PEM y de prefijo que no se detectan (probado con `exo secrets --kb`, 0 hallazgos)
- `engine/src/secretos.rs`, `escanea_linea` (PEM exige que la línea siguiente sea base64 puro) y `PREFIJOS` (`\b` inicial).
- `-----BEGIN RSA PRIVATE KEY-----` seguido de `Proc-Type:`/`DEK-Info:`; cabecera, línea en blanco, cuerpo; cabecera y cuerpo en blockquote (`> `); cabecera en un append y cuerpo en otro; `MY_TOKEN_ghp_<36>` (el `_` anterior anula el `\b`). Todos pasan limpios. Es la apuesta de alta precisión del brief, pero la clave privada es el caso de mayor daño.

### 4. `exo secrets --staged` fuera de un repo sale 1 con el volcado de uso de `git diff --no-index`
- `engine/src/gitx.rs`, `lineas_anadidas_staged`. En un directorio sin git, git cae a `--no-index` y el error es `unknown option 'cached'` más ~100 líneas de ayuda; no dice que no es un repositorio. El test `secrets_staged_fuera_de_repo_falla_claro` solo comprueba que stderr contiene «git», así que pasaría con cualquier mensaje.

### 5. `exo secrets` sin `--staged` no mira `.distill/`, pero el pre-commit sí
- `walker::walk_notas` salta los directorios ocultos. Un token en `.distill/x.md` se rechaza al commitear, pero el escaneo manual que el brief ofrece como cobertura de la deuda vieja no lo ve.

### 6. Número de línea de `write new` desplazado en 1
- `engine/src/escritor.rs`, `escribe_nueva`: el título entra como línea 1, así que un secreto en la línea 1 del `--from` se reporta como «línea 2». Está comentado en el código, pero el mensaje no lo explica al usuario.

## No pude juzgar

- `scripts/test-versiones.sh`, `test-docs-vivos.sh`, `test-docs-sin-local.sh`, `check-prosa-cli.sh`, `test-hooks-json.sh`, `test-rutas-personales.sh`, `plugin-bump-gate.sh`: la copia del repo no tiene `.git` y fallan en el arranque; no verificado.
- Escenario «KB real» (`exo secrets --json` sobre la KB del usuario): fuera de mi carpeta y prohibido por el encargo; no verificado.
- `write new` / `write append` sobre una nota con cuerpo no vacío en el índice: no hay modelo de embeddings sin red, así que probé con bitácoras de cuerpo vacío (sin trozos); el gate no depende del índice, pero el camino con reindexado posterior no se ejecutó.
- El comportamiento del hook en Windows/Git Bash: no verificado.
