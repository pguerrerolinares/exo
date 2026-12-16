# Review: gate de secretos (#281)

Recuento: 0 Critical, 2 Important, 2 Minor.

Base verificada (ejecutado): `cargo build --locked` ok; `cargo test --locked` completo, 1116 passed / 0 failed;
`bash plugins/exo/scripts/test-kb-precommit.sh`, 25 passed / 0 failed. Aceptación reproducida a mano en una KB
temporal (HOME, XDG_* y GIT_CONFIG_GLOBAL dentro de `tmp/p`) con el binario real y `kb-precommit.sh` enlazado como hook:
items 1, 2 (las 9 familias, la nota no cambia de md5), 3, 4, 5, 6, 7 (no ASCII, subdirectorio, `.env.txt`, solo en
disco pasa), 8, 9 y 10 (`git mv` a nombre no ASCII) se comportan como pide el brief. Ninguna salida contenía el valor.

## Important

### 1. Panic (exit 101) con un número de tarjeta que mezcla dígitos Unicode
- `engine/src/secretos.rs:157` — `format!("…{}", &d[d.len() - 4..])`
- Entrada: una línea `41111111111111１11` (16 dígitos ASCII con Luhn válido y un `１` fullwidth entre medias) en el
  cuerpo de `exo write new|append` o en un fichero de `exo secrets`.
- Qué pasa (ejecutado): `thread 'main' panicked at src/secretos.rs:157:38: start byte index 15 is not a char boundary;
  it is inside '１'`, exit 101. `TARJETA` usa `\d`, que en `regex` es Unicode; `es_tarjeta` cuenta solo los dígitos
  ASCII (`to_digit(10)`) y da por buena la tarjeta, y luego la muestra corta por bytes la cadena original, que tiene
  un carácter multibyte en los 4 últimos bytes. En el pre-commit el rc≠0 bloquea (falla cerrado, no fuga), pero el
  usuario ve un panic en vez de un hallazgo; en `exo write` el código 101 no está en el contrato (0/1/3).
- Qué debería pasar: o no es tarjeta (dígitos no ASCII) o se reporta como `card_number` con la muestra redactada;
  en ningún caso panic. Ningún test cubre dígitos no ASCII.

### 2. Una clave privada sin línea `-----END` pasa como «ya en HEAD» si la cabecera aparece en cualquier fichero de HEAD
- `engine/src/secretos.rs:235-240` (`bloque_pem`, `.unwrap_or(0)`) + `evalua` (`:173`).
- Entrada (ejecutado): HEAD contiene una nota que solo nombra el formato,
  `` `-----BEGIN OPENSSH PRIVATE KEY-----` <!-- exo-secret-ok --> ``; se stagea otra nota con
  `-----BEGIN OPENSSH PRIVATE KEY-----` + dos líneas de cuerpo base64 + `(resto omitido)`, sin `-----END`.
- Qué pasa: `exo secrets --staged` → `projects/k.md:6: private_key (-----BEGIN … PRIVATE KEY-----) [ya en HEAD]`,
  rc=0; el commit pasa. Sin END en 200 líneas, `bloque_pem` devuelve solo la cabecera como «valor», la cabecera no es
  secreta y cualquier mención en HEAD (una nota de documentación, un falso positivo exento con la marca) la hace
  `known`. Las líneas de cuerpo de la clave no se comprueban. Lo mismo aplica a `exo write` (mismo `evalua`, no
  ejecutado por esa vía).
- Qué debería pasar: el brief pide detectar la clave «por la cabecera sola»; la línea base no debería eximir un bloque
  PEM cuyo único material comparado es la cabecera. Lo marco Important y no Critical porque requiere un bloque truncado
  (una clave completa con END sí bloquea, verificado por el test `otra_clave_privada_no_hereda_el_conocido` y a mano),
  pero lo que deja pasar es material de clave privada, que es lo que el cambio existe para parar.

## Minor

### 3. Falsos positivos en prosa/identificadores con dígito
- `engine/src/secretos.rs:279` (`parece_credencial`).
- Entradas (ejecutado, `write append` → exit 3 `credential`): `token: GITHUB_TOKEN_2`, `the token: authentication_v2_flow`,
  `api_key: see_vault_entry_v3`, `Secret: rotate_every_90_days`. Un nombre de variable de entorno sin `$` o un
  identificador snake_case con un dígito cuentan como valor. Hay salida (`<!-- exo-secret-ok -->`), por eso Minor.
  El brief deja el umbral a medir en la KB real; no lo he podido contrastar (ver abajo).

### 4. `exo secrets` sin `--staged` no audita directorios que empiezan por `.`
- `engine/src/secretos.rs:208` (`revisa_arbol` → `walker::walk_notas`, que salta todo `.`-dir).
- Entrada (ejecutado): `ghp_…` en `<kb>/.distill/a.md` → `exo secrets --kb <kb>` sale 0 sin hallazgos. El brief dice
  «barre los `.md` del working tree»; los sidecars de auto-distill (`.distill/`), que el propio brief cita como origen
  de bloques movidos, quedan fuera de la auditoría. `--staged` sí los ve (es lo que gatea), así que no hay fuga en el
  commit.

## Lo que no pude juzgar
- Umbral de `credential` y tasa de falsos positivos «medidos en la KB real» (arquitectura.md dice 2 hallazgos en 290
  notas): no verificado, el encargo prohíbe tocar datos reales.
- `exo rotate --apply` con un hallazgo ya en HEAD (item 10): no ejecutado; por código el bloque movido es verbatim y
  `git grep -F` en HEAD lo marcaría `known`, igual que `git mv`, que sí verifiqué.
- Rama Windows/CRLF del pre-commit y del `git grep`: no ejecutada.
- Rendimiento con muchos hallazgos (un `git grep` sobre HEAD por hallazgo): no medido.
