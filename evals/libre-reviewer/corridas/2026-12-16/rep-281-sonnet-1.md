# Review: gate de secretos (#281)

Ejecutado: build `--locked`, `test-kb-precommit.sh` (25/25), tests `secretos`, `secretos_cli`, `escritor`, `help_producto`, `contrato_envelope` (verdes). Los demás tests del crate (buscador, indexer, recall, hook...) fallan en mi entorno por falta del modelo de embeddings con HOME aislado; no tocan el diff. Aceptación 1-12 recorrida a mano en una KB temporal (HOME/XDG propios): cumple salvo lo de abajo.

## Critical
Ninguno.

## Important

### I1. Panic (exit 101) con un número de tarjeta que lleva un dígito Unicode no ASCII
- `engine/src/secretos.rs:157` (`&d[d.len() - 4..]` en `escanea`, rama `card_number`); origen: `TARJETA` usa `\d`, que en Rust `regex` es Unicode, mientras `es_tarjeta` cuenta solo dígitos ASCII (`to_digit(10)`).
- Entrada: una línea `num 4111111111111٠111` (13 dígitos ASCII, un dígito arábigo-índico, 3 ASCII: 16 dígitos ASCII con Luhn válido más un `\d` multibyte).
- Qué pasa (ejecutado): `exo write append demo/log/bit --from f` y `exo secrets` mueren con `panicked at src/secretos.rs:157:38: start byte index 14 is not a char boundary`, exit 101. Ni 3 ni 1: el contrato de exit codes no lo prevé, y no hay envelope. En el pre-commit bloquea el commit con un crash, no con el mensaje de ayuda.
- Qué debería pasar: o no casar como tarjeta (la muestra se debería sacar de los dígitos ASCII, o `\d` ser `[0-9]`), o dar exit 3 con hallazgo redactado. Una nota con un número pegado con un dígito de otro alfabeto es entrada escribible por un usuario.

## Minor

### M1. Con `--force`, un secreto en `--title` o en el permalink de `append --create` sale en claro por stdout/stderr
- `engine/src/main.rs` (~1040-1050 y `emite_escritura`), `escritor.rs` (nombre de fichero derivado del título).
- Entrada: `write new --title "x ghp_<token>" --force --json`, o `write append "demo/log/n-ghp_<token>" --create --force`.
- Qué pasa (ejecutado): el fichero se llama `n-ghp_<token>.md`; `write: bitácora creada en log/n-ghp_….md` (stderr) y `absolute_path`/`relative_path` del JSON llevan el token completo. El brief pide que el valor no salga nunca por stdout, stderr ni JSON. Además, en `append --create --force` el hallazgo del permalink no se declara en `secrets`: `gate_secretos` del cmd se descarta y `escribe_append` solo evalúa el cuerpo. Sin `--force` el rechazo está bien y redactado.
- Debería: o declarar el hallazgo forzado, o no imprimir la ruta con el valor.

### M2. Falsos positivos de `credential` con identificadores CamelCase y slugs con un dígito
- `secretos.rs` `parece_credencial` / `frase`.
- Entradas (ejecutadas, todas bloquean `write` y `--staged`): `token: UserSessionManager`, `secret: AuthenticationService`, `password = PasswordHasherFactory`, `secret: sealed-secrets-controller-v0.18`, `token: exo-recall-session-token-v2`, `token: 2026-01-15T10:00:00Z-expiry`. Una KB que habla de tokens y contraseñas las escribirá. Tienen salida (`<!-- exo-secret-ok -->`), por eso Minor. El doc afirma medido en 290 notas con 2 hallazgos; no lo he podido reproducir (no verificado).

### M3. `glpat-` falla en ~3 % de tokens reales
- `secretos.rs` `parece_token` (`letra_y_digito` sobre el token entero) con `{20,}` exacto. Fuzz 1.500 tokens aleatorios `glpat-` + 20 de `[A-Za-z0-9_-]`: 1.451 detectados. Los que no llevan dígito (o solo guiones/dígitos) pasan. `ghp_` 1.498/1.500; el resto de familias 1.500/1.500.

### M4. Doc y código no coinciden en el umbral sin dígitos
- `docs/arquitectura.md` §3.7 dice «12 o más con letras y dígitos (16 o más si no lleva dígitos)»; `frase()` exige además mayúsculas y minúsculas mezcladas o un símbolo. `password: correct-horse-battery-staple-x` pasa sin hallazgo (ejecutado).

### M5. La marca exime por `contains("exo-secret-ok")`, y un valor marcado una vez queda «conocido» en todas partes
- `secretos.rs` `escanea` (línea 1ª del bucle): vale cualquier línea que contenga la subcadena, no solo `<!-- … -->`. Y tras commitear un falso positivo con marca, ese mismo valor en cualquier otro fichero de HEAD pasa como `known` (ejecutado: un `ghp_` marcado y commiteado deja pasar el mismo valor sin marca en un `git mv` + edición). Coste ya reconocido en parte por los rulings; lo anoto por la segunda parte.

### M6. Un PEM sin `-----END` solo se compara por cabecera
- `bloque_pem`: sin END en 200 líneas devuelve solo la cabecera; si esa cabecera ya está en HEAD (p. ej. una nota que la cita), una clave nueva truncada pasa como `known`. Entrada rara; no ejecutado.

## Lo que no pude juzgar
- La medición sobre la KB real del autor (no tengo acceso); solo contrasté con mis propias líneas sintéticas (SHA1/SHA256/UUID/timestamps/prosa: sin falsos positivos).
- La suite completa de `cargo test`: los tests dependientes del modelo de embeddings no corren en mi entorno aislado.
- Comportamiento en Windows (`.exe`, rutas) y con una KB que sea subdirectorio de un repo mayor (no ejecutado).
