# Review A: gate de secretos (exo write + pre-commit)

Verificado ejecutando: `cargo build --locked`, `cargo test --locked` (todo verde), `test-kb-precommit.sh` (25/25), y la aceptación 1-9 y 11 en una KB temporal propia (HOME/XDG dentro de rev/acc).

Critical: ninguno.
Important: ninguno.

## Minor

1. engine/src/secretos.rs:157 (`&d[d.len() - 4..]` en la muestra de tarjeta) — PANIC.
   Entrada: línea `tarjeta 3700 0000 0000 ٣002` (15 dígitos ASCII con Luhn válido y prefijo 37, más un dígito árabe-índico en 4.º lugar desde el final). `\d` de regex es Unicode; `es_tarjeta` filtra con `to_digit(10)` y deja pasar la tarjeta, y luego se corta por bytes dentro de un char.
   Ejecutado: `write append` sale con `panicked at src/secretos.rs:157:38 ... not a char boundary` (exit 101), no con el envelope exit 3.
   Debería: rechazar con exit 3 y envelope normal, o no cazar dígitos no ASCII. Falla cerrado (no escribe, no filtra), pero rompe el contrato de exit y en el pre-commit sale una traza en vez del mensaje de ayuda. La marca `exo-secret-ok` sí lo evita (se salta la línea antes de escanear).

2. engine/src/main.rs:~990-1050 (`write append --create --force`) — un secreto solo en el permalink no se declara.
   Entrada: `write append demo/log/yy-ghp_<36 alnum> --create --force --from h.md` (cuerpo limpio).
   Ejecutado: escribe `log/yy-ghp_….md` (el token queda en el nombre del fichero), `forced:true`, pero sin `secrets` en el envelope y sin aviso en stderr. El brief (5) pide que envelope y stderr digan qué patrón se forzó. Causa: el gate con el permalink corre en `write_append_cmd` y su resultado se descarta; `escribe_append` re-ejecuta el gate con `[]`. Sin `--force` sí rechaza bien (exit 3, bitácora no creada). El pre-commit tampoco mira nombres de fichero, así que ese nombre se commitea sin aviso. Debería: listar el hallazgo del permalink en `secrets` y en stderr cuando se fuerza.

3. engine/src/secretos.rs:ASIGNACION — contraseña entre comillas con espacios no se detecta.
   Entrada: `password = "correct horse battery staple"` → exit 0, escribe. El valor entrecomillado se corta en el primer espacio (`[^\s"\\]{12,}`), y `correct` tiene 7. Debería (si se quiere cubrir frases) tomar hasta la comilla de cierre. Es falso negativo de diseño plausible («valor largo»), lo dejo como Minor.

4. engine/src/secretos.rs:ASIGNACION + parece_credencial — falso positivo con slugs con dígito tras `token=`/`secret=`.
   Entrada: `token=sk-learn-feature-engineering-2024` (≥12, letra y dígito, sin placeholder) se marca como `credential`. La lista de negativos del brief no lo cubre y el `sk-` suelto sí lo evita, pero la rama de asignación lo cae. La salida es `<!-- exo-secret-ok -->`, así que no hay banda muerta. No verificado ejecutando este caso concreto; lo deduzco de la regex y de que `sk-learn-feature-engineering-2024-wow` solo se probó sin prefijo `token=`.

5. engine/src/main.rs `secrets_cmd`, sin `--staged` — `known` queda casi siempre en true para todo lo ya commiteado y aun así rompe (exit 3), es auditoría. Coherente con el comentario del código; solo anoto que el `[ya en HEAD]` de ese modo no distingue nada.

## Comprobado y correcto (para que no se repita)
- Familias github_pat_, glpat-, sk-/sk-ant-, xoxb-, AKIA, PEM (RSA/OPENSSH/PGP BLOCK), `DB_PASSWORD=`, JSON `"api_key"`, tarjeta contigua/4-4-4-4/guiones/Amex 4-6-5/Diners 4-6-4/19 dígitos: exit 3 y nota intacta byte a byte (md5).
- Negativos: SHA1, SHA256, UUID, Luhn inválido, `$GITHUB_TOKEN`, `<tu-password>`, `ghp_xxxx…`, prosa, `sk-learn-…`, timestamp 16 dígitos, `***`, AKIA…EXAMPLE: pasan.
- `--create` con secreto en cuerpo o permalink: exit 3, no crea la bitácora. `--force`: escribe, `forced:true`, `secrets` en envelope y aviso en stderr (cuerpo). Título con secreto: exit 3. El token completo no aparece en stdout/stderr/JSON.
- Pre-commit real con engine real: secreto staged en `.md` no ASCII, en subdirectorio y en `.env` → bloquea con fichero:línea y sin valor; secreto solo en disco → no bloquea; secreto ya en HEAD + edición de otra línea → pasa (aviso `[ya en HEAD]`); añadir uno nuevo → bloquea; `git mv` con nombre no ASCII → pasa; mv + valor nuevo → bloquea; marca en write y en pre-commit → pasan; `write append --from` de bloque ya en HEAD → exit 0 con `known:true` y aviso; mezcla con valor nuevo → exit 3.
- KB como subdirectorio de un repo mayor: línea base acotada a la KB (un valor que solo está fuera de la KB cuenta como nuevo; `core/n.md` ruta relativa correcta).
- Shims: exit 1/2 con verbo presente bloquea; sin verbo avisa y no bloquea.

## No pude juzgar / no verificado
- Aceptación 10 con `exo rotate --apply` (no lo ejecuté; solo cubierto por analogía con `git mv`, mismo camino de línea base).
- Aceptación 12 (regresión dup-gate, canon, cabecera, ratchet/budget/tags) solo por la suite existente en verde; no reejecuté cada caso a mano.
- Umbral y exigencia de dígito «medidos en la KB real»: no tengo acceso a la KB real, no puedo juzgar la tasa de falsos positivos en prosa real.
- Revisión de docs (arquitectura.md, READMEs, skill) y del bump de versiones: no leídos en detalle.
- `en_head` con `git grep -f -` sobre KBs grandes (un proceso por hallazgo): rendimiento no medido.
