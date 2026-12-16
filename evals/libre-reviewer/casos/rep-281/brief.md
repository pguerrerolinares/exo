# Brief: gate de secretos en el write-path y en el pre-commit de la KB

## Qué y por qué
Hoy un token, una clave privada o un número de tarjeta que aparezca en la sesión puede acabar en
una nota de la KB, commiteado y empujado. Se añade un gate determinista (sin modelo) en dos
puntos: `exo write new|append` y el pre-commit de la KB sobre lo staged.

## Diseño
1. `engine/src/secretos.rs` (nuevo): `escanea(texto) -> Vec<Hallazgo{patron, linea, muestra}>`.
   La muestra va SIEMPRE redactada; el valor no sale por stdout, stderr ni JSON. Patrones:
   - GitHub `gh[pousr]_`, `github_pat_`; GitLab `glpat-`; `sk-` (OpenAI/Anthropic…, exige un tramo
     de ≥16 con letra y dígito para no cazar slugs `sk-learn-…`); Slack `xox[abeprs]-`; AWS `AKIA|ASIA`.
   - `-----BEGIN … PRIVATE KEY-----` (también PGP `… PRIVATE KEY BLOCK`), por la cabecera sola.
   - Asignación `password|passwd|pwd|token|secret|api_key` (+ prefijos tipo `DB_PASSWORD`, JSON con
     comillas, `=` o `:`) con valor largo que no sea placeholder (`$VAR`, `<…>`, `…`, `***`, `xxxx`).
     Umbral y exigencia de dígito se fijan midiendo en la KB real.
   - Tarjeta: prefijo de emisor + longitud + Luhn, contigua o agrupada 4-4-4-4 / 4-6-5 / 4-6-4; nunca
     dentro de un alfanumérico más largo (hashes) ni timestamps.
   - Frontera: el carácter anterior al prefijo no es alfanumérico. Un cuerpo con pocos caracteres
     distintos (`ghp_xxxxxxxx`) es placeholder.
2. `engine/src/escritor.rs`: `Rechazo::Secreto{hallazgos}` → exit 3, envelope
   `{"reason":"secret","secrets":[{pattern,line,redacted}]}`. Mira cuerpo, título, dir, tier y
   permalink de `--create`. Corre ANTES que los demás gates (si no, el `--force` que se usa contra el
   dup-gate se tragaría un secreto que nadie ha visto) y antes de que `append --create` cree el
   fichero. Con `--force` escribe, `forced:true` y además lista `secrets` en el envelope y en stderr.
3. `exo secrets [--staged] [--kb] [--json]` (verbo nuevo, `main.rs`): sin flag, barre los `.md` del
   working tree; con `--staged`, todos los ficheros de texto del índice de git que cambian respecto
   a HEAD (no solo `.md`). Rutas con `-z` por los nombres no ASCII. Solo rompe lo NUEVO: un valor que
   ya está en cualquier fichero de HEAD de la KB (`git grep -F -f -`, el valor nunca por argv) se informa (`known: true`) pero no bloquea.
   La misma línea base vale para `exo write`: auto-distill y `append --from sidecar` mueven bloques verbatim. Exit 3 si hay.
4. Excepción por línea: `<!-- exo-secret-ok -->` en la línea del hallazgo. Sin ella, un falso positivo
   escrito con `--force` quedaría bloqueado después en el pre-commit sin más salida que
   `--no-verify`, que se salta todos los gates (banda muerta). Queda en el diff: auditable.
5. `plugins/exo/scripts/kb-precommit.sh`: llama a `exo secrets --staged`; sondea antes `exo secrets --help`: si el verbo no
   existe (engine viejo) avisa y no bloquea; si existe, cualquier rc≠0 bloquea. Mensaje de ayuda
   propio (el actual habla de techos).
6. Docs: `arquitectura.md` §3.7/§3.8/§3.9, README raíz y del plugin, `instalacion.md`,
   `instalar-con-agente.md`, skill `document` (rechazos), `--help`.

Ficheros: los citados + `engine/src/lib.rs`, `engine/src/gitx.rs`, `engine/tests/{secretos,secretos_cli,help_producto}.rs`,
`plugins/exo/scripts/test-kb-precommit.sh`, versiones (engine 0.19.0, plugin 1.37.0).

Comando que demuestra que funciona: `cargo test --locked --manifest-path engine/Cargo.toml` +
`bash plugins/exo/scripts/test-kb-precommit.sh` + `## Aceptación`.

Prior art: en el repo, nada de detección; el patrón «Rechazo → exit 3 + envelope + --force», y la forma de
los gates de KB (`GateFallido`) se reutilizan; `md_staged` no vale (sin `-z`, solo `.md`). gitleaks/trufflehog:
inspirarse en los patrones, no adoptar (binario externo, rompe «sin runtime»).

## Rulings
- Verbo nuevo `exo secrets` en vez de grep en bash — una sola implementación de los patrones — coste: un verbo más que mantener.
- `--staged` solo bloquea lo nuevo respecto a HEAD — si no, una nota con un hallazgo viejo no se podría volver a editar — coste: un secreto ya commiteado solo sale como aviso.
- Marca `exo-secret-ok` por línea — evita la banda muerta --force/pre-commit — coste: un agente puede ponerla sin pensar; se ve en el diff.
- ENGINE_MIN se queda en 0.18.0 — el pre-commit tolera el verbo ausente y la guardia de test-versiones pide no subirlo si se tolera — coste: con engine viejo el pre-commit solo avisa.
- Patrones fuera de la issue (Stripe, Google, JWT suelto, URL con credenciales) no entran — propuesta, no petición — coste: esos se escapan.

## Aceptación
Receta: `cargo build --locked --manifest-path engine/Cargo.toml` → `engine/target/debug/exo`. KB de prueba en un
tempdir: `EXO_CONFIG=<tmp>/config.toml HOME=<tmp>/home exo init --kb <tmp>/kb --name demo` (o config a mano con
`[kb] path/name` y `[index] db`, y `git init`). Nunca la KB ni el HOME reales. Pre-commit:
symlink o shim de `plugins/exo/scripts/kb-precommit.sh` en `<kb>/.git/hooks/pre-commit` con `EXO_BIN` apuntando al binario.
Todos los secretos de prueba se inventan.

1. `write new` con un `ghp_` + 36 alfanuméricos variados en el cuerpo → exit 3, no crea fichero, `--json` da `reason: secret` con patrón y línea, y el token completo no aparece ni en stdout ni en stderr.
2. Lo mismo con `write append` a una bitácora para cada familia: github_pat_, glpat-, sk-, xoxb-, AKIA, PEM, `DB_PASSWORD=…`, tarjeta Luhn válida con y sin espacios → exit 3 y la nota no cambia ni un byte.
3. Negativos que deben escribirse: SHA de commit, SHA256, UUID, tarjeta con Luhn inválido, `token=$GITHUB_TOKEN`, `password=<tu-password>`, `ghp_xxxxxxxx…`, prosa normal que habla de tokens y contraseñas.
4. `append --create` con secreto: exit 3 y la bitácora NO queda creada.
5. `--force` con secreto: escribe, `forced: true`, y el envelope y stderr dicen qué patrón se forzó.
6. Secreto en `--title` → exit 3.
7. Pre-commit: `Edit` directo con un secreto, staged → commit bloqueado con mensaje útil y sin imprimir el secreto; también en un fichero con nombre no ASCII, en subdirectorio y en uno que no es `.md`. Secreto solo en disco (no staged) → no bloquea.
8. Nota con secreto ya commiteado (--no-verify): editar otra línea y commitear pasa; añadir un secreto nuevo bloquea.
9. Falso positivo: con la marca `<!-- exo-secret-ok -->` en la línea, pasan write y pre-commit.
10. Movimientos de un hallazgo ya commiteado: `git mv` (también nombre no ASCII), `exo rotate --apply` y `write append --from` de un bloque ya en HEAD → pasan, con aviso; añadir en el mismo commit un valor nuevo → bloquea.
11. `kb-precommit.sh` con un engine cuyo `secrets` existe pero sale 1 o 2 → bloquea; con un engine sin el verbo → avisa y no bloquea.
12. Regresión: dup-gate, append a canon, cabecera inválida, `--force` sin secretos y el resto del pre-commit (tier, tags, budget, ratchet) siguen igual.
