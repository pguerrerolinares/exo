# Arreglos (memauto-v1)

- INVARIANTE: `engine/tests/fixtures/hook/claude/claude-2.1.317-probe.jsonl` es medida congelada (10 líneas, capturadas por el dueño). No se le añaden líneas "documentadas": si un guard necesita un evento que no trae, el guard se declara NoSoportado en `hook/matriz.rs`.
- INVARIANTE: todo centinela de sesión se escribe solo con `journal::escribe_centinela`, que crea `sessions/` si falta; nadie hace `File::create` suelto junto al journal.
- INVARIANTE: la captura filtra texto libre con `captura::filtra`, que usa `secretos::escanea` (cualquier nivel) más la regex laxa; los formatos de credencial se añaden en `secretos.rs`, no en captura.

## E10: recordatorio clásico en la primera sesión de un state dir nuevo
- Falla: tras SessionStart no existía `sessions/` ni `captura.ok`; Stop decía "¿Cierras sesión?".
- Causa: `escribe_centinela` hacía `File::create` sin crear el directorio, y el primer evento de un state nuevo es SessionStart (antes que cualquier journal); el error se tragaba.
- Cambio: `create_dir_all` del padre en `escribe_centinela` (único escritor). Test `el_centinela_se_escribe_aunque_el_state_dir_sea_nuevo`.

## Secretos: PEM y formatos comunes llegaban a la bandeja y al git de la KB
- Falla: solo se quitaba la línea `-----BEGIN`; cuerpo base64 y `-----END` se commiteaban; JSON `"password": "…"`, `--password x`, `scheme://user:pass@host` y `Bearer <JWT>` pasaban, con `secreto_omitido=false`.
- Causa: `captura.rs` tenía su propia regex por líneas, más débil que `secretos.rs`, y no entendía bloques multilínea; y `secretos.rs` no cubría esos formatos (el gate de pre-commit tampoco).
- Cambio: `filtra` descarta de una cabecera PEM `PRIVATE KEY-----` hasta `-----END` (o fin) y cualquier línea con hallazgo de `secretos::escanea`; `secretos.rs` añade url-credentials (A), bearer-jwt (A) y asignación con comillas/flag (B); la regex laxa de captura admite `"password":` y `--password x`. Tests en `tests/captura.rs` y `tests/secretos.rs`. No cubre prosa ("la contraseña es …"): fuera de alcance.

## Fixture congelado modificado por un arreglo anterior
- Falla: se había añadido una línea SessionEnd inventada al golden de Claude para que pasara la matriz.
- Causa: `captura-cierre` estaba Soportado en Claude sin un SessionEnd observado.
- Cambio: fixture y `hook_claude.rs` vuelven a 10 líneas; `captura-cierre` pasa a NoSoportado en Claude (matriz, test de tabla, y se quita el hook `SessionEnd` de `hooks.json` por `hook_coherencia`); plugin 1.38.1. Consecuencia: en Claude el borrador no se cierra al SessionEnd; lo promueve el barrendero por ociosidad (`[captura] ociosa_s`). PENDIENTE del dueño: recapturar el golden con `scripts/smoke-claude.sh` (gasta Claude real; no se hizo), y entonces volver a Soportado, restaurar `SessionEnd` en hooks.json y la fila del README.

## SessionEnd de Claude: desconectarlo por no estar en el golden rompió 10 escenarios
- Falla: el arreglo anterior declaró `captura-cierre` NoSoportado en Claude y quitó `SessionEnd` de `hooks.json`; E2, E3, E5–E9, E14–E16 quedaron en rojo (la sesión no se asienta al cerrar).
- Causa: se resolvió un conflicto de test (el golden 2.1.317 no trae SessionEnd) apagando el comportamiento.
- INVARIANTE: `hooks.json` registra `SessionEnd` para Claude y el guard actúa. La matriz lo dice con `Soporte::Documentado` (ni se inventa la línea en el golden ni se desconecta el guard).
- Observado de verdad el 2026-12-17 con Claude Code 2.1.337 (`claude -p`, repo y KB de prueba): llega `SessionEnd` con `reason: "other"`, `session_id`, `transcript_path`, `cwd`; el barrendero desacoplado sobrevive al cierre y commitea en la KB en <6 s. Falta recapturar el golden con `scripts/smoke-claude.sh` para pasar a `Soportado`.
