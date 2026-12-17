# Review: gate de secretos (#281)

Ejecutado: `cargo build --locked`, `cargo test --locked` completo (verde), `test-kb-precommit.sh` (25/25), y a mano contra una KB temporal
(HOME/XDG propios): aceptación 1-9 y 11 sobre el binario, hook real como `.git/hooks/pre-commit`. Tres mutaciones en mi copia (quitar el gate de
`append --create`, quitar título/dir del gate, `en_head` siempre falso): los tests las cazan. Copia restaurada.

## Important

### I1. Panic (exit 101) con un número de tarjeta que mezcla dígitos ASCII y Unicode
- `engine/src/secretos.rs:157` (`format!("…{}", &d[d.len() - 4..])` en `escanea`), con `TARJETA` (`\d` es Unicode en `regex`) en :84.
- Entrada: una línea con 15 dígitos ASCII que pasan emisor+Luhn y un dígito no ASCII dentro de la racha, p. ej. `378282246310٥005` (en `write new --from`, `write append` o en un `.md` staged).
- Pasa: `m.as_str()` tiene 16 chars pero `d` (solo ASCII) tiene 15 → entra como Amex válido; `muestra` se corta por bytes sobre `m.as_str()`, no sobre los dígitos, y cae dentro de un char multibyte: `panicked ... start byte index 13 is not a char boundary`, rc=101. Verificado con `exo write new`.
- Debería: no entrar en pánico; `exo secrets --staged` en el pre-commit sale con 101 (el hook bloquea el commit con el mensaje de «SECRETO» sin que haya hallazgo) y `exo write` sale con un código fuera del contrato (0/1/2/3). Raro de escribir a mano, pero es texto que un usuario puede pegar (números con dígitos árabes/devanagari pegados a una racha ASCII).

## Minor

### M1. El pre-commit descarta el aviso de lo «ya en HEAD» cuando pasa
- `plugins/exo/scripts/kb-precommit.sh` (bloque secretos): `out="$(...)"` solo se imprime si rc≠0.
- Entrada: `git mv` / `exo rotate --apply` de una nota con un hallazgo ya commiteado. Brief (aceptación 10): «pasan, con aviso». `exo secrets --staged` sí imprime `[ya en HEAD]`, pero el hook lo traga; el commit pasa en silencio.

### M2. Error del propio engine mostrado como «Lo staged parece llevar un SECRETO»
- `kb-precommit.sh`: cualquier rc≠0 pone `secretos=1`. Con rc=1/2/101 (git falla, panic de I1, KB sin repo) el usuario lee el recuadro de secreto y la salida del error, sin hallazgos. Bloquear es lo pedido (aceptación 11); solo el mensaje engaña.

### M3. Falsos positivos de `credential` con identificadores
- `secretos.rs` `parece_credencial`/`letra_y_digito`. Entradas: `token: next_page_token_v2_rotation`, `secret: managed_by_vault_v2` (prosa/código con un `v2`) → `credential`. Salida: exit 3 en write y pre-commit; hay salida con la marca, pero es ruido en una KB que habla de código. (El brief fija umbral midiendo en la KB real; no he podido medirlo.)

### M4. PEM sin `-----END` en 200 líneas: línea base = solo la cabecera
- `secretos.rs` `bloque_pem` (`unwrap_or(0)`). Entrada: clave pegada truncada (sin END) mientras HEAD ya contiene alguna cabecera `-----BEGIN … PRIVATE KEY-----` (p. ej. prosa que la cita): el valor «conocido» es solo la cabecera → el cuerpo nuevo pasa como `known` y no bloquea. No ejecutado; deducido del código.

## Menores de cobertura (fuera de lo que pide el brief, solo constancia)
- Tarjetas con dígitos no ASCII (sin mezcla) no se detectan; Diners 4-4-4-2, 17 dígitos y UnionPay no entran (el brief no los lista).
- `Authorization: Bearer …`, `sk_live_…` y `scheme://user:pass@` no se detectan (el brief los deja fuera, salvo Bearer que no nombra).

## Verificado conforme al brief (resumen)
Aceptación 1, 2 (ghp/github_pat/glpat/sk/xoxb/AKIA/PEM/DB_PASSWORD/tarjetas con y sin espacios), 3, 4, 5, 6 (título y dir), 7 (nombre no ASCII, subdirectorio, `.env.json`, `.txt`, solo-disco no bloquea), 8, 9, 10 (`git mv` no ASCII; valor nuevo en el mismo commit bloquea), 11: OK; el valor no sale por stdout/stderr/JSON.
No verificado: `exo rotate --apply` y `append --from` de bloque en HEAD solo por los tests existentes (verdes), no a mano; KB como subdirectorio de un repo mayor (`--relative`, `git grep HEAD` acotado); Windows; aceptación 12 más allá de la suite existente (verde).

## No pude juzgar
- Calibración real de umbrales (falsos positivos sobre la KB real): no tengo acceso a ella.
- Claridad de la documentación (§3.7-3.9, READMEs, skill): no la he leído línea a línea.
