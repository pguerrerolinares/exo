# Review B: gate de secretos (#281)

Revisé el diff contra el brief. Lo comprobé ejecutando en `repo-B`, con `cargo build --locked` y el binario `exo` sobre una KB de prueba creada con `exo init` dentro de `rev/t/` (HOME, XDG y config apuntando ahí). Instalé `kb-precommit.sh` como hook de esa KB. Todos los secretos de prueba son inventados.

Resultado de la verificación:

- `cargo test --locked`: verde. Todos los `test result` dicen `0 failed`.
- `bash plugins/exo/scripts/test-kb-precommit.sh`: 25 passed, 0 failed.

Criterios de aceptación que comprobé a mano y que se cumplen:

- **1.** `write new` con `ghp_` da exit 3 y no crea fichero. El JSON da `reason: secret`, `line: 2` y `ghp_…`, y el token no sale ni por stdout ni por stderr.
- **2.** Por `write append` probé github_pat_, glpat-, sk-proj-, sk-ant-, xoxb-, AKIA, `DB_PASSWORD=`, `"api_key": "…"` en JSON, y tarjetas Visa/MC/Amex/Diners contiguas y agrupadas 4-4-4-4, 4-6-5 y 4-6-4. Todos dan exit 3 y la nota queda con el mismo sha1.
- **3.** Los negativos del brief se escriben todos. También pasan un timestamp con fracción de 16 dígitos, un número de 17 dígitos, `sk-learn-…`, `${VAR}` y `{{ secrets.X }}`.
- **4.** `append --create` con secreto da exit 3 y no crea la bitácora.
- **5.** `--force` escribe, pone `forced: true` y lista `secrets` en el envelope y en stderr.
- **6.** Un secreto en `--title`, en `--dir` o en `--tier` da exit 3 con `line: null`.
- **7.** Lo staged bloquea en `año ñandú.md`, `日本語/ノート.md`, un subdirectorio, `config/.env` y `.json`, también con el commit lanzado desde un subdirectorio. Un secreto solo en disco no bloquea.
- **8.** Editar otra línea de una nota con secretos viejos (AKIA, password, PEM) pasa. Añadir un AKIA nuevo bloquea.
- **9.** La marca `exo-secret-ok` deja pasar la línea.
- **10.** Pasan `git mv` (también a un nombre no ASCII), `rotate --apply` y `append --from` de un bloque ya en HEAD. `git mv` más un valor nuevo bloquea. Un PEM nuevo con la misma cabecera que uno ya en HEAD bloquea.
- **11.** Lo cubre `test-kb-precommit.sh`.

## Important

### I1: el pre-commit no da el «aviso» de lo ya conocido

- **Dónde:** `plugins/exo/scripts/kb-precommit.sh:59-62`.
- **Entrada que lo dispara:** `git mv` de una nota con un secreto ya commiteado, o `exo rotate --apply` seguido de `git commit`.
- **Qué pasa:** `exo secrets --staged` imprime las líneas `… [ya en HEAD]` y sale con 0. El script solo hace `echo "$out"` cuando rc≠0, así que el commit pasa sin decir nada. Lo verifiqué: `git mv` dio rc=0 con stdout y stderr vacíos. Lanzado a mano, `exo secrets --staged` sí listaba los hallazgos conocidos.
- **Qué debería pasar:** el criterio de aceptación 10 pide «pasan, con aviso». El ruling «coste: un secreto ya commiteado solo sale como aviso» cuenta con que ese aviso exista. Tal como está, un secreto commiteado con `--no-verify` no vuelve a mencionarse en ningún commit, y solo lo encuentra un `exo secrets` sin flags lanzado a mano.

## Minor

### M1: un secreto en el permalink, escrito con `--force`, no se declara

- **Dónde:** `engine/src/main.rs:992`, donde se descarta el valor devuelto por `gate_secretos`. Relacionado con `engine/src/escritor.rs` (`escribe_append` llama a `gate_secretos(kb, &[], …)`).
- **Entrada que lo dispara:** `exo write append "demo/log/x-AKIAQ3EGRT5YHN7KLM2P" --create --force --from limpio.md --json`.
- **Qué pasa:** escribe la bitácora y da `forced: true`, pero el envelope no trae `secrets` y stderr no dice qué patrón se forzó. Lo verifiqué.
- **Qué debería pasar:** el brief §2 dice que con `--force` se listan `secrets` en el envelope y en stderr, y que el gate mira el permalink de `--create`. Pasa igual sin `--create`, con un permalink ya indexado.

### M2: pánico con dígitos Unicode pegados a un número de tarjeta

- **Dónde:** `engine/src/secretos.rs:157`. Este `&d[d.len() - 4..]` corta por bytes, y la regex `TARJETA` usa `\d`, que es Unicode.
- **Entrada que lo dispara:** una línea `num 4111111111111111９９ fin`, con dos dígitos de ancho completo (`９`) al final.
- **Qué pasa:** `write append` muere con `panicked at src/secretos.rs:157:38: start byte index 18 is not a char boundary` y exit 101. `exo secrets` revienta igual sobre ese fichero, aunque el pre-commit lo bloquea por rc≠0. Lo verifiqué. El mensaje de pánico de esta toolchain no incluye la cadena, así que no hay fuga.
- **Qué debería pasar:** exit 3 con la muestra redactada, o no ser hallazgo. La entrada es rebuscada.

### M3: en un rechazo solo por secretos sale también el texto de los techos

- **Dónde:** `plugins/exo/scripts/kb-precommit.sh:136-151`. El bloque nuevo se añade y el genérico sigue saliendo siempre.
- **Entrada que lo dispara:** un commit cuyo único fallo es un secreto.
- **Qué pasa:** tras el mensaje propio salen «NO subas kbx_budget_max…» y «PÁRTELA… exo rotate». No tienen nada que ver con un secreto. Lo verifiqué.
- **Qué debería pasar:** el brief §5 pide un «mensaje de ayuda propio (el actual habla de techos)». El propio sale, pero sigue saliendo también el de techos, que despista.

### M4: falsos positivos en referencias de código

- **Dónde:** `engine/src/secretos.rs:72-79` (`ASIGNACION`) y `:279-288` (`parece_credencial`).
- **Entrada que lo dispara:** `access_token=process.env.ACCESS_TOKEN_2` y `token: github_token_2024_rotation_note`.
- **Qué pasa:** las dos dan exit 3. En cambio `password: os.environ["…"]` y `api_key = config.get_api_key2()` pasan.
- **Qué debería pasar:** el brief deja el umbral a lo que se mida en la KB real. La salida existe (la marca). Lo anoto por si la medición de `arquitectura.md` («dos hallazgos en 54.114 líneas») no cubría prosa técnica de este tipo. No lo verifiqué contra la KB real.

## Lo que no pude juzgar

- **Las cifras de falsos positivos de `arquitectura.md`:** salen de la KB del autor, que no puedo leer por los límites del encargo. No verificado.
- **Los criterios de aceptación 11 y 12:** el 11 solo con los stubs de `test-kb-precommit.sh`. Del 12 comprobé a mano la cabecera inválida y `write new` sin secretos. El dup-gate y el append a canon solo los vi a través de `cargo test`, que está en verde. Mi intento manual de append a canon falló al sacar el permalink, así que no cuenta.
- **Rutas no UTF-8 en el índice:** `gitx::staged` devuelve error y el pre-commit bloquea. Es el lado seguro, pero no lo ejecuté.
- **Windows/macOS:** no ejecutado.
