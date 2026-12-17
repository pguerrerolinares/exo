# Plan: gate de secretos en `exo write` y en el pre-commit de la KB

> For agentic workers: ejecución con `exo:orchestrate`.

**Goal:** que un token, una clave privada o un número de tarjeta no llegue a una nota de la KB ni a un commit de la KB sin que alguien lo haya marcado a propósito (issue 281).

**Architecture:** un detector puro y determinista (`engine/src/secretos.rs`, solo `regex` + Luhn propio) con dos niveles: A bloquea, B solo se informa. Lo consumen dos puntos: `exo write new|append` (variante nueva de `Rechazo`, exit 3) y un subcomando `exo secrets` que el pre-commit de la KB llama sobre las líneas añadidas del index. El único escape es una marca en la propia línea, igual en los dos puntos.

**Tech Stack:** Rust (MSRV 1.95, crate `regex` ya presente, sin dependencias nuevas), bash (`kb-precommit.sh`).

**Modo:** libre

**Global Constraints:**
- Sin dependencias nuevas en `engine/Cargo.toml`.
- Ningún mensaje, envelope, log ni test imprime el valor de un secreto: solo regla, línea y muestra enmascarada (`<4 primeros caracteres>…(<longitud>)`; para PEM y tarjeta, solo el nombre de la regla).
- Los fixtures de secretos de los tests se construyen por concatenación en tiempo de ejecución (`format!("gh{}_{}", "p", …)`), nunca como literal completo en el fuente: un literal dispararía el push protection del remoto.
- Marca de escape literal: `exo:allow-secret`. Una línea que la contiene no produce hallazgos de nivel A ni B y se cuenta en `allowed`.
- Nombres de regla (campo `rule`), exactos: `github-token`, `gitlab-token`, `slack-token`, `aws-access-key`, `sk-key`, `private-key`, `card-number` (nivel A); `generic-assignment` (nivel B).
- `reason` del rechazo en el envelope: `"secret"`.
- Exit codes de `exo secrets`: 0 limpio (también con solo nivel B), 3 con algún hallazgo de nivel A, 1 error real.
- Código de otros proyectos: las regex de gitleaks y ripsecrets (MIT) se pueden adaptar con atribución en un comentario de cabecera de `secretos.rs`; nada de TruffleHog ni de otro código AGPL/GPL.
- Reglas duras del repo: `git -C`, stagear rutas explícitas, subir `version` del plugin si se toca `plugins/exo/`, declarar en el commit lo que no se vio correr.

## Cierre de ola

- `cargo fmt --check --manifest-path engine/Cargo.toml && cargo clippy --manifest-path engine/Cargo.toml --all-targets --locked -- -D warnings` → verde = exit 0
- `cargo test --manifest-path engine/Cargo.toml --locked` → verde = `test result: ok` en todos los binarios de test, 0 failed
- `f=0; for t in plugins/exo/scripts/test-*.sh scripts/test-hooks-json.sh scripts/test-versiones.sh scripts/test-exec-bit.sh scripts/test-rutas-personales.sh scripts/test-shellcheck.sh scripts/test-docs-vivos.sh scripts/test-docs-sin-local.sh scripts/check-prosa-cli.sh; do bash "$t" </dev/null >/dev/null 2>&1 || { echo "FALLA $t"; f=1; }; done; exit $f` → verde = ninguna línea `FALLA`

## Mutación

- `.`: manual

## Recursos compartidos

- `engine/target/` (caché de cargo): cada worktree de tarea compila el suyo; no se comparte.
- `engine/src/lib.rs`: solo lo toca Task 1 (declara el módulo).
- La KB real del usuario: ninguna tarea la lee ni la escribe. Solo el evaluador la escanea, en lectura y con salida enmascarada.

## Prior art

- https://github.com/gitleaks/gitleaks (`config/gitleaks.toml`, MIT): inspirarse — fuente de las regex de prefijo; 218 de 221 compilan con el crate `regex`. Se adaptan las siete familias del plan, no el fichero entero.
- https://github.com/sirwart/ripsecrets (MIT, Rust): inspirarse — lista de prefijos y PEM; su heurística de aleatoriedad no se trae (la entropía no se usa como detector).
- https://github.com/mongodb/kingfisher (Apache-2.0): ignorar — workspace enorme con validación por red.
- TruffleHog (AGPL): ignorar — no se puede vendorizar.
- detect-secrets (Yelp): inspirarse — sus filtros (UUID, placeholders, cadenas secuenciales) son los casos negativos de los tests.
- arXiv 2307.00714 (comparativa de 9 detectores): adoptar — las regex genéricas y la entropía dan la mayoría de falsos positivos; de ahí que `generic-assignment` no bloquee.
- GitHub push protection (bloquea solo alta confianza, avisa del resto): adoptar — es el reparto nivel A / nivel B.
- `engine/src/escritor.rs:22` (`Rechazo`): adoptar — el gate es una variante más; `main.rs:542` ya la lleva a exit 3 y al envelope.
- `plugins/exo/scripts/kb-precommit.sh:60` (patrón `rules --check`, exit 2 = engine viejo): adoptar — mismo `case` para el subcomando nuevo.
- `engine/src/gitx.rs:245` (`md_staged`): ignorar — no usa `-z` y pierde los nombres no ASCII (issue 291); el modo `--staged` lista sus rutas con `--name-only -z`.

## Aceptación

Receta: `cargo build --manifest-path engine/Cargo.toml --release --locked`; el binario es `engine/target/release/exo` (llámalo `EXO`). KB de prueba: un directorio temporal con `git init`, una nota `log/prueba-bitacora.md` con frontmatter `tier: log` y un commit inicial; todo `exo write` lleva `--kb <tmp>`; `write new` necesita además `--db <tmp>/idx.db`, creado antes con `EXO index --kb <tmp> --db <tmp>/idx.db` (no uses `--force` para esquivar el índice). Fabrica los secretos de prueba tú mismo con la forma correcta (no uses ninguno real): p. ej. `ghp_` + 36 alfanuméricos, `AKIA` + 16 mayúsculas/dígitos, una tarjeta de prueba pública como 4111 1111 1111 1111.

- token en append: `EXO write append` con un cuerpo que lleva un token de GitHub de prueba, sin y con `--json` → se cumple si sale con exit 3, la nota no cambia en disco, el mensaje nombra `github-token` y la línea, el envelope trae `data.reason == "secret"` con `rule`, `line` y `sample`, y el token completo no aparece en stdout ni en stderr (compruébalo con `grep -F`).
- bitácora nueva: `EXO write append --create` a una bitácora que no existe, con un token de prueba en el cuerpo → se cumple si exit 3 y el fichero no queda creado.
- nota nueva: `EXO write new` con una clave privada PEM de prueba (cabecera, dos líneas base64, pie) en el cuerpo → se cumple si exit 3 y el fichero no se crea.
- force no lo salta: el append del primer escenario con `--force` → se cumple si sigue saliendo con exit 3 (la apuesta: `--force` es para forma, no para secretos).
- marca de escape: el mismo cuerpo con `exo:allow-secret` en la línea del token → se cumple si la escritura pasa con exit 0.
- prosa técnica normal: un append con un hash de commit de 40 hex, un SHA256 de 64 hex, un UUID, un ID de arXiv, `password=<tu-contraseña>` y `token=$TOKEN` → se cumple si pasa con exit 0.
- tarjeta: un cuerpo con 4111 1111 1111 1111 → exit 3 con `card-number`; el mismo número con un dígito cambiado (Luhn roto) → exit 0; un decimal largo como `0.4237585663795471` → exit 0.
- pre-commit: en la KB de prueba, con el hook `plugins/exo/scripts/kb-precommit.sh` instalado y `EXO` en el PATH, edita a mano una nota cuyo nombre lleva tilde, `ñ` y raya (`año — prueba.md`) añadiendo un token de prueba en un segundo hunk lejos del primero, `git add` y `git commit` (y otra vez con `git commit -a`) → se cumple si el commit se rechaza nombrando ese fichero, la línea real y la regla; con la marca en la línea, el commit pasa.
- deuda vieja no bloquea: commitea un token de prueba con `--no-verify`, luego cambia otra línea de otra nota y commitea normal → se cumple si ese commit pasa (el hook mira solo las líneas añadidas).
- engine viejo: el hook con un `exo` que no conoce `secrets` (un script falso que sale con 2 a ese subcomando y delega el resto) → se cumple si el commit pasa con un aviso por stderr.
- regresión: `EXO write append` y `EXO write new` sin secretos se comportan como antes (exit 0, nota escrita, `forced` ausente o `false`), y los gates previos siguen rechazando (append a una nota `tier: stable` → exit 3).
- KB real: `EXO secrets --json` sobre la KB configurada del usuario (la que da `exo config`; solo lectura) → se cumple si termina sin error y da el recuento por regla; anota el número de hallazgos de nivel A y de nivel B por regla. No abras las líneas señaladas: si hay nivel A, es `Pendiente humano`.

## Decisiones

Apuesta de la versión: bloquear solo lo que se reconoce con alta confianza por prefijo o checksum, y que el escape sea una marca visible en la línea en vez de `--force`. La invalidaría que el escaneo de la KB real dé más de 5 hallazgos de nivel A que resulten ser falsos positivos: entonces las regex están mal acotadas y el gate enseñaría a marcar por rutina.

Ruling: `--force` no salta el gate de secretos, al contrario de lo que pide la issue («`--force` auditable») — hoy `--force` es un bit que apaga todos los gates y el envelope no dice cuál; un agente que fuerza por formato colaría un secreto, y un write forzado chocaría después con el pre-commit sin salida propia. La marca en la línea es el mismo escape en los dos puntos y queda grepeable en la KB — coste si está mal: un cambio de 3 líneas en `escribe_nueva`/`escribe_append` y un test.
Ruling: `password=`/`token=`/`secret=` genéricos no bloquean (nivel B, solo informados por `exo secrets`), al contrario de la lista de la issue — sin nota: lo mínimo y reversible; la literatura da precisiones del 6–46 % a las reglas genéricas sobre código y 0,36–0,45 sobre prosa — coste si está mal: una contraseña en claro con esa forma entra en la KB; subirla a nivel A es mover una regla de lista.
Ruling: el pre-commit mira solo las líneas añadidas del index, no la KB entera — un hallazgo viejo en cualquier nota bloquearía todos los commits y la única salida sería `--no-verify`, que apaga todos los gates — coste si está mal: un secreto ya commiteado no se detecta al commitear; lo cubre `exo secrets --kb` a mano.
Ruling: subcomando nuevo `exo secrets` en vez de regex en bash — el hook ya llama al binario para `ratchet`, `budget` y `rules`; una sola lista de reglas — coste si está mal: una superficie pública más que mantener.
Ruling: no se implementa el checksum CRC32 de los tokens de GitHub ni la coincidencia exacta contra el inventario de secretos del usuario — cambio mínimo en código existente; la segunda obliga al binario a leer secretos — coste si está mal: más falsos positivos con tokens de ejemplo de longitud completa. Van como propuestas en el cierre.
Ruling: el plugin sube de 1.36.1 a 1.36.2 (en Task 3) — se toca `plugins/exo/` y el gate de bump lo exige — coste si está mal: conflicto trivial con otra rama que también suba la versión.

Ruling: aplicados del deductivo solo los cambios con prueba ejecutada o código leído (rutas no ASCII, parser por contadores de hunk, cita y versión a Task 3, orden de gates, `--create`, float como tarjeta, ruta literal de la KB fuera del plan); de sus 14 escenarios de aceptación entran los cuatro que discriminan un producto roto y el resto queda en `deductivo.md` — la sección tiene tope de 12 — coste si está mal: un fallo que solo cazaría un escenario descartado.

## Pendiente humano

- Revisar uno a uno los hallazgos de nivel A que dé el escaneo de la KB real (leer posibles secretos exige aprobación).
- Si aparece un secreto real en la KB o en su historial: rotarlo y decidir si se reescribe el historial.

## Olas

- Ola 1: T1 (detector puro).
- Ola 2, en paralelo: T2 (gate en write) y T3 (subcomando), `Files` disjuntos, las dos consumen T1.
- Ola 3: T4 (pre-commit, docs y versión), consume T3.

### Task 1: Detector `secretos`

**Files:**
- Create: `engine/src/secretos.rs`
- Modify: `engine/src/lib.rs`
- Test: `engine/tests/secretos.rs`

**Interfaces:**
- Produces: `pub enum Nivel { A, B }`
- Produces: `pub struct Hallazgo { pub regla: &'static str, pub nivel: Nivel, pub linea: usize, pub muestra: String }`
- Produces: `pub struct Escaneo { pub hallazgos: Vec<Hallazgo>, pub permitidas: usize }`
- Produces: `pub fn escanea(texto: &str) -> Escaneo`
- Produces: `pub const MARCA_PERMITE: &str = "exo:allow-secret"`

**Tests:** (fixtures por concatenación; `linea` es 1-based)
- `github_token_clasico`: `ghp_` + 36 alfanuméricos da un hallazgo `github-token` nivel A. Falla si la regla exige otro largo.
- `github_token_familias`: `gho_`, `ghu_`, `ghs_`, `ghr_` + 36 y `github_pat_` + 82 (`[A-Za-z0-9_]`) dan `github-token`. Falla si solo cubre `ghp_`.
- `github_prefijo_corto_no_dispara`: `ghp_` + 10 caracteres y la palabra `ghp_xxx` dan 0 hallazgos. Falla si casa por prefijo sin largo.
- `gitlab_token`: `glpat-` + 20 de `[A-Za-z0-9_-]` da `gitlab-token`. Falla si falta la regla.
- `slack_token`: `xoxb-` y `xoxp-` seguidos de ≥ 10 de `[A-Za-z0-9-]` dan `slack-token`; `xoxo-` no. Falla si la clase de letra es abierta.
- `aws_access_key`: `AKIA` + 16 de `[A-Z0-9]` da `aws-access-key`; `AKIA` + 16 en minúsculas no; el mismo valor pegado dentro de una palabra alfanumérica más larga no. Falla si no hay límite de palabra.
- `sk_key`: `sk-` + 20 o más de `[A-Za-z0-9_-]` da `sk-key` (cubre `sk-ant-…` y `sk-proj-…`); `sk-learn` y `sk-` + 8 no. Falla si casa palabras con guion.
- `pem_con_cuerpo`: cabecera `-----BEGIN RSA PRIVATE KEY-----`, una línea base64 de ≥ 20 caracteres y pie da un hallazgo `private-key` en la línea de la cabecera; vale también `OPENSSH`, `EC` y sin algoritmo. Falla si exige `RSA`.
- `pem_sin_cuerpo_no_dispara`: la cabecera sola en una frase de prosa («busca `-----BEGIN PRIVATE KEY-----`») da 0. Falla si casa la cabecera aislada.
- `tarjeta_luhn_valida`: `4111 1111 1111 1111`, `4111-1111-1111-1111` y `4111111111111111` dan `card-number`. Falla si no admite separadores.
- `tarjeta_luhn_rota`: `4111 1111 1111 1112` da 0. Falla si no se valida Luhn.
- `tarjeta_iin_desconocido`: 16 dígitos Luhn-válidos que empiezan por `9` dan 0. Falla si acepta cualquier prefijo (IIN admitidos: `4`; `51`–`55`; `2221`–`2720`; `34`, `37`; `6011`, `65`).
- `digitos_dentro_de_hex_no_son_tarjeta`: un SHA256 de 64 hex que contiene 16 dígitos seguidos da 0. Falla si falta el límite alfanumérico.
- `decimal_largo_no_es_tarjeta`: `0.4237585663795471` y `1,5105105105105100` dan 0 (un run de dígitos precedido de punto o coma decimal no es candidato). Falla si la mantisa de un float pasa por tarjeta.
- `prosa_tecnica_limpia`: hash de 40 hex, SHA256, UUID, `arXiv 2307.00714`, un timestamp de 13 dígitos y una URL con query larga dan 0 hallazgos de nivel A. Falla si alguna regla es demasiado ancha.
- `asignacion_generica_es_nivel_b`: `password=` + 20 caracteres aleatorios da `generic-assignment` nivel B; también `token:` y `secret =` y `api_key=`. Falla si sale como A.
- `asignacion_placeholder_no_dispara`: `password=<tu-contraseña>`, `token=$TOKEN`, `secret=${X}`, `password=xxxxxxxxxxxxxxxx`, `token=` + 40 hex, `token=` + UUID dan 0. Falla si los placeholders o los hashes cuentan.
- `marca_permite`: una línea con token de GitHub y `exo:allow-secret` da 0 hallazgos y `permitidas == 1`. Falla si la marca no se cuenta.
- `marca_no_cubre_otras_lineas`: marca en la línea 1 y token en la línea 3 da un hallazgo en `linea == 3`. Falla si la marca vale para todo el texto.
- `muestra_enmascarada`: la `muestra` de un `github-token` es `ghp_…(40)` y no contiene el resto del token; la de `private-key` y `card-number` es el nombre de la regla. Falla si se filtra el valor.
- `varios_en_un_texto`: tres secretos en líneas 2, 5 y 9 dan tres hallazgos ordenados por línea. Falla si corta en el primero.

**Verificación:** `cargo test --manifest-path engine/Cargo.toml --locked --test secretos` → `test result: ok`. Más el Cierre de ola.

**Review Focus:**
- Regex sin límite de palabra que casa dentro de base64 o de un hash. Tests `aws_access_key`, `digitos_dentro_de_hex_no_son_tarjeta`.
- La muestra enmascarada filtra el valor por una regla con prefijo corto. Test `muestra_enmascarada`.
- CRLF: un texto con `\r\n` da los mismos números de línea. Añade el caso a `varios_en_un_texto`.
- Las regex se compilan una vez (`std::sync::LazyLock`), no por llamada.

**Notas:** cabecera del fichero con la atribución: «Familias de prefijo adaptadas de gitleaks (MIT © Zachary Rice) y ripsecrets (MIT © Brian Smith)». Verifica los titulares de copyright en el `LICENSE` de cada repo antes de escribirlos; si no puedes abrirlos, cita solo proyecto y licencia.

### Task 2: Gate de secretos en `exo write`

**Files:**
- Modify: `engine/src/escritor.rs`
- Test: `engine/tests/escritor.rs`
- Test: `engine/tests/rechazo_envelope.rs`

**Interfaces:**
- Consumes: `pub fn escanea(texto: &str) -> Escaneo` @Task 1
- Consumes: `pub struct Hallazgo { pub regla: &'static str, pub nivel: Nivel, pub linea: usize, pub muestra: String }` @Task 1
- Produces: `Rechazo::Secreto { hallazgos: Vec<Hallazgo> }`

**Tests:**
- `append_con_token_se_rechaza_sin_escribir`: append con un `github-token` devuelve `Rechazo::Secreto` y el fichero queda byte a byte igual. Falla si escribe antes de escanear.
- `append_con_token_y_force_se_rechaza`: lo mismo con `forzar = true` devuelve `Rechazo::Secreto`. Falla si el gate va dentro del `if !forzar`.
- `nueva_con_pem_se_rechaza_sin_crear`: `escribe_nueva` con una clave PEM en el cuerpo devuelve `Rechazo::Secreto` y el fichero no existe; igual con `forzado: true`. Falla si crea la nota.
- `nueva_con_token_en_el_titulo_se_rechaza`: un `aws-access-key` en el título devuelve `Rechazo::Secreto`. Falla si solo se escanea el cuerpo.
- `append_con_pem_largo_sale_como_secreto`: append con una clave PEM de 20 líneas devuelve `Rechazo::Secreto`, no `CuerpoLargo`. Falla si el gate de forma corre antes.
- `append_con_marca_pasa`: el token con `exo:allow-secret` en su línea se escribe. Falla si la marca no llega al gate.
- `append_con_solo_nivel_b_pasa`: un cuerpo con `password=` + 20 aleatorios se escribe. Falla si el nivel B bloquea.
- `el_data_del_rechazo_secreto`: `Rechazo::Secreto{..}.data()` es `{"reason":"secret","findings":[{"rule":"github-token","line":2,"sample":"ghp_…(40)"}]}`. Falla si las claves no están en inglés o se filtra el valor.
- `el_display_del_rechazo_secreto_nombra_regla_linea_y_marca`: el `Display` contiene `github-token`, `línea 2` y `exo:allow-secret`, y no contiene `--force`. Falla si el mensaje ofrece `--force` como salida.
- `write_append_con_secreto_y_json_sale_3` (por binario, en `rechazo_envelope.rs`): exit 3 y envelope con `data.reason == "secret"`. Falla si `main.rs` no lo reconoce como `Rechazo`.

**Verificación:** `cargo test --manifest-path engine/Cargo.toml --locked --test escritor --test rechazo_envelope` → `test result: ok`. Más el Cierre de ola.

**Review Focus:**
- Orden de gates en append: el de secretos corre el primero (antes del de tier y del de forma) y antes de tocar disco. Un PEM de más de 15 líneas tiene que salir como `Secreto`, no como `CuerpoLargo`, cuyo mensaje ofrece `--force`. Tests `append_con_token_y_force_se_rechaza` y `append_con_pem_largo_sale_como_secreto`.
- `write append --create` (crea la bitácora con cuerpo constante): no debe romperse. Los tests existentes de `--create` siguen verdes.
- El texto de ayuda de `--force` en `main.rs` dice hoy qué salta; este plan no lo toca en esta tarea (lo hace Task 3, que es dueña de `main.rs`).
- Solo los hallazgos de nivel A entran en `Rechazo::Secreto`.

### Task 3: Subcomando `exo secrets`

**Files:**
- Modify: `engine/src/main.rs`
- Modify: `engine/src/gitx.rs`
- Modify: `plugins/exo/skills/document/SKILL.md`
- Modify: `plugins/exo/.claude-plugin/plugin.json`
- Modify: `plugins/exo/.codex-plugin/plugin.json`
- Modify: `.claude-plugin/marketplace.json`
- Test: `engine/tests/secrets_cmd.rs`
- Test: `engine/tests/gitx_lineas_staged.rs`
- Test: `engine/tests/help_producto.rs`

**Interfaces:**
- Consumes: `pub fn escanea(texto: &str) -> Escaneo` @Task 1
- Produces: `exo secrets [--kb <DIR>] [--staged] [--json]`
- Produces: `pub fn lineas_anadidas_staged(dir: &Path) -> Result<Vec<(String, usize, String)>>` (ruta relativa, número de línea en el fichero staged, texto de la línea añadida; solo ficheros `.md` añadidos o modificados)

**Tests:**
- `secrets_kb_limpia_sale_0`: un directorio con dos `.md` sin secretos sale con 0 y stdout dice `0` hallazgos. Falla si el exit depende de que existan ficheros.
- `secrets_con_nivel_a_sale_3`: un `.md` con un `github-token` sale con 3 y la salida trae `ruta:línea`, la regla y la muestra enmascarada, no el token. Falla si imprime el valor.
- `secrets_solo_nivel_b_sale_0`: un `.md` con `password=` + 20 aleatorios sale con 0 y lo lista como aviso. Falla si el nivel B rompe el exit.
- `secrets_json_envelope`: con `--json`, `data` tiene `findings` (lista de `{path, line, rule, level, sample}`), `warnings` (misma forma, nivel B), `allowed` (entero) y `by_rule` (objeto regla → recuento). Falla si falta `allowed` (lo permitido tiene que verse).
- `secrets_ignora_git_y_no_md`: un token dentro de `.git/` o de un `.png` no se informa. Falla si recorre todo el árbol.
- `secrets_staged_solo_lineas_anadidas`: repo con un token ya commiteado en `a.md`; se añade una línea limpia a `b.md` y se stagea → exit 0. Falla si escanea el fichero entero.
- `secrets_staged_token_nuevo_sale_3`: se stagea una línea nueva con token en `b.md` → exit 3 con `b.md:<línea real en el fichero>`. Falla si la línea es la del diff y no la del fichero.
- `secrets_staged_marca_pasa_y_cuenta`: la línea nueva lleva `exo:allow-secret` → exit 0 y `allowed == 1`. Falla si lo permitido no se informa.
- `secrets_staged_fuera_de_repo_falla_claro`: `--staged` en un directorio sin git sale con 1 y un mensaje que lo dice. Falla si sale con 0 en silencio.
- `write_append_create_con_secreto_no_crea_la_bitacora` (por binario): `write append --create` a una bitácora inexistente con un token en el cuerpo sale con 3 y el fichero no existe. Falla si `--create` crea la nota antes de que el gate rechace.
- `lineas_anadidas_staged_linea_que_parece_cabecera`: una línea añadida cuyo texto es `++ b/x.md` y otra que es `@@ -1 +1 @@` se devuelven como líneas de contenido con su número. Falla si el parser las toma por cabeceras.
- `lineas_anadidas_staged_numera_bien`: con dos hunks en un fichero, las líneas devueltas llevan su número en la versión staged. Falla si el segundo hunk arrastra el offset del primero.
- `lineas_anadidas_staged_fichero_nuevo_y_ruta_con_espacios`: un `.md` nuevo con espacios y tilde en el nombre devuelve todas sus líneas con la ruta exacta. Falla si el quoting de git rompe la ruta.

**Verificación:** `cargo test --manifest-path engine/Cargo.toml --locked --test secrets_cmd --test gitx_lineas_staged --test help_producto` → `test result: ok`. Más el Cierre de ola.

**Review Focus:**
- Rutas: `git diff --cached --name-only -z --no-renames --diff-filter=AM`, partido por NUL; no se reutiliza `md_staged` (pierde los nombres no ASCII, issue 291). Test `lineas_anadidas_staged_fichero_nuevo_y_ruta_con_espacios`.
- Parche por fichero: `git diff --cached -U0 --no-color --no-ext-diff --no-textconv -- <ruta>`, con el parser guiado por los contadores del hunk (`@@ -a,b +c,d @@` dice cuántas líneas siguen), no por el prefijo de cada línea. Tests `lineas_anadidas_staged_numera_bien` y `lineas_anadidas_staged_linea_que_parece_cabecera`.
- La variante del enum de comandos se llama `Secrets(ArgsSecrets)` (lo exige el regex de `scripts/test-docs-vivos.sh`), y la pantalla de ayuda nueva entra en `PANTALLAS` de `engine/tests/help_producto.rs`.
- `plugins/exo/skills/document/SKILL.md` cita `exo secrets` y la marca en una o dos líneas (lo exige `scripts/check-prosa-cli.sh` para cerrar la ola); versión 1.36.2 en los tres manifiestos (`scripts/test-versiones.sh`).
- Una clave PEM staged: la cabecera y el cuerpo son líneas añadidas contiguas; el escaneo de `--staged` se hace sobre las líneas añadidas de cada fichero unidas en orden, con el mapa a su línea real. Añade el caso a `secrets_staged_token_nuevo_sale_3`.
- `--kb` sigue la precedencia de los demás subcomandos (flag > `$EXO_KB` > config).
- El `--help` de `write new --force` y `write append --force` pasa a decir que no salta el gate de secretos; el del subcomando describe exit 0/3 y la marca.

**Notas:** texto humano por defecto: una línea por hallazgo `<ruta>:<línea> <regla> <muestra>`, los avisos de nivel B con prefijo `aviso:`, y una línea final `secrets: <n> hallazgos, <m> avisos, <k> permitidas`.

### Task 4: Pre-commit de la KB, docs y versión

**Files:**
- Modify: `plugins/exo/scripts/kb-precommit.sh`
- Modify: `plugins/exo/scripts/test-kb-precommit.sh`
- Modify: `docs/arquitectura.md`

**Interfaces:**
- Consumes: `exo secrets [--kb <DIR>] [--staged] [--json]` @Task 3

**Tests:** (casos nuevos en `test-kb-precommit.sh`, con el `exo` recién compilado o el stub que ya use ese test)
- `secreto staged bloquea`: `exo secrets --staged` sale con 3 → el hook sale distinto de 0 y reenvía la salida por stderr. Falla si el hook ignora el exit 3.
- `sin secretos pasa`: exit 0 → el hook no añade fallo. Falla si cualquier salida cuenta como fallo.
- `engine viejo avisa y pasa`: exit 2 → stderr contiene `kb-precommit: el engine no conoce «secrets»; secretos sin verificar` y el hook no falla por eso. Falla si un engine viejo bloquea todos los commits.
- `error del engine bloquea`: exit 1 → el hook falla. Falla si un fallo real pasa por limpio.
- `el mensaje de bloqueo nombra la marca`: con exit 3, stderr contiene `exo:allow-secret`. Falla si el bloqueo no dice cómo salir.

**Verificación:** `bash plugins/exo/scripts/test-kb-precommit.sh` → `OK`; `BASE=main bash scripts/plugin-bump-gate.sh` → exit 0. Más el Cierre de ola.

**Review Focus:**
- El chequeo va sobre `"$KB"` con `--staged` (necesita el index), no sobre el snapshot de `checkout-index`.
- Intersección con los otros gates del hook: un commit bloqueado solo por secretos sale con la marca; uno bloqueado por secretos y por otro gate muestra los dos motivos (no se corta en el primero). Caso en el test.
- `arquitectura.md`: §3.7 describe el gate de write (regla, exit 3, la marca, que `--force` no lo salta) y §3.8 el paso nuevo del pre-commit con su `case` de exit; todo `exo secrets` citado existe (lo comprueba `test-docs-vivos.sh`).
- La cita en `document/SKILL.md` y la versión 1.36.2 ya las dejó Task 3: no se vuelve a subir la versión.
