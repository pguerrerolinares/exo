# Fábrica — memoria sin humano (campaña `memauto`)

Idea: que la memoria de exo se escriba y se consolide aunque nadie invoque `/document` ni `/distill`.

## Diagnóstico medido (2026-12-17)

Fuente: 411 transcripts de `~/.claude/projects/*/*.jsonl` (2025-12 → 2026-12-17), una sola
máquina y una sola persona (Paul, autor de exo). Scripts: `tasa.py`, `tasa2.py`, `tasa3.py`
(scratchpad de la sesión; no versionados). **No hay telemetría de la empresa en esta máquina**:
«en la empresa nadie los usa» es el informe de Paul, no un dato medido aquí.

- Sesiones sobre el umbral del recordatorio (≥50 líneas o ≥20 KB): **392**. Con `document`: **194 (49,5 %)**.
  Con ≥1 Edit/Write: 192/249 (**77,1 %**). Con ≥5: 151/174 (**86,8 %**).
- Por mes: 09 → 28,6 % · 10 → 49,1 % · 11 → 72,4 % · 12 → 40,0 %.
- `distill`: **13 sesiones** en ~15 semanas (≈0,9/semana).
- **Las 194 pasaron por un turno humano**: en 59 sesiones el slash lo tecleó la persona; en las
  otras 135 el agente llamó al skill tras un mensaje humano. De esas 169 llamadas, 100 siguen a un
  mensaje con «document…», 4 a «cierra/guarda» y 65 a otra cosa; de esas 65 leí 14 al azar y las 14
  son un consentimiento o una orden («sí», «mergeado», «cerramos», «apúntalo en la bitácora»).
  Ninguna sale de un evento del harness. El autor, con el hábito hecho, llega al 77–87 %; quien no
  conoce exo no tiene ese turno.
- Sesiones headless (`sdk-cli`): **0 de 65** documentan. No hay humano que diga «sí».
- El recordatorio `Stop` (`document-remind.sh`): `systemMessage` (lo ve la persona, no el
  modelo), **una vez por sesión, en el primer `Stop` que supera el umbral**: sale al principio
  del trabajo, no al cierre. Aparece en 359 de 392 transcripts; 54 % de esas sesiones documentan,
  sin poder atribuirle nada: **no escribe en el reflex-log** (0 eventos de 11.896), así que su
  efecto no es medible hoy.
- El journal por sesión (`~/.exo/state/sessions/`) no registra si la sesión escribió en la KB:
  no existe el denominador «sesiones con trabajo» ni el numerador «con memoria escrita».
- Coincide con lo ya medido en la KB: campaña M (0/240 búsquedas por iniciativa, 0/47 tras el
  aviso), memory packet 8 % de cumplimiento, «una regla que se cita y se ignora es un comentario».
- Restricción ya decidida por Paul (`core/doctrina-agentes.md`): la KB markdown en git es la
  única fuente de verdad; auto-memory nativa de Claude Code OFF. La captura automática escribe
  en la KB, no en un almacén paralelo.

## Decisiones

- Decisión: nombres `memauto-v1` (plan, escenarios, guiones, tag `fabrica/memauto-v1`) — hay otra campaña de fábrica hoy en exo que ya usa `v1` (worktree `fabrica-v1`, `~/.fabrica/exo/*-v1`) — si está mal, un tag con nombre raro.
- Decisión: no se abre worktree `fabrica-vN`; se trabaja en el worktree de la sesión (`claude/fabrica-document-distill-1a1119`), que ya parte de la punta local de `main` (ec54aca) — evita anidar worktrees — si está mal, nada.
- Decisión: no se mergea a `main` local al terminar; queda rama + tag — exo es público y en uso, y el encargo dice que Paul decide qué sale; mergear es un `git merge --ff-only` de su mano — si está mal, un comando.

## Prior art (2026-12-17; [V] verificado en fuente por el scout, [M] de memoria)

| Qué | Veredicto | Por qué |
|---|---|---|
| Sleep-time compute, arXiv 2504.13171, y «Dreaming» de Letta [V] | inspirarse | Patrón: consolidar en segundo plano, disparado al compactar o tras N pasos, con review antes de aplicar. Sus números (5x menos cómputo, +13/+18 %) son de razonamiento matemático, no de calidad de KB. |
| MemGPT/Letta, arXiv 2310.08560 [M] | inspirarse | Escribir «en caliente» depende de que el modelo se acuerde: el mismo fallo. Vale el aviso de presión de memoria (≈ `PreCompact`). |
| claude-mem (Apache-2.0, no AGPL) [V] | inspirarse | El hook solo encola y un worker externo destila; tag `<private>`. SQLite opaco, append-only, sin tiers ni canon; no mide nada («not a measured recall»). |
| Auto-memory de Claude Code, Codex, Windsurf, Cursor [V/terciario] | inspirarse (Codex: elegibilidad por ociosidad, consolidación diferida, techo duro) / ignorar como sustituto | Todas son locales por usuario; ninguna resuelve una KB de equipo en git. |
| Mem0 2504.19413, Generative Agents 2304.03442, LongMemEval 2410.10813 [V abstract] | inspirarse | Consolidar como operación delta contra lo existente; registro crudo + reflexión diferida. |
| arXiv 2505.16067 (experience-following) y MINJA 2503.03704 [V abstract] | adoptar como restricción | Una memoria errónea auto-escrita se re-recupera y se compone; el contenido de tools/web de un transcript puede envenenar una KB compartida. Lo automático no toca canon sin filtro. |

Hechos del harness [V en code.claude.com/docs/en/hooks]: `SessionEnd` existe (`reason`, `transcript_path`),
no bloquea y tiene **1,5 s de presupuesto compartido que el `timeout` de un hook de plugin no sube**;
`PreCompact` existe (`trigger` manual|auto); `"async": true` solo en hooks `command` y `claude -p` los
mata al cerrar («start a fully detached process»); `Stop` puede bloquear (`stop_hook_active`, tope 8);
`transcript_path` se escribe asíncrono; `claude -p` sin recursión: `--settings '{"disableAllHooks": true}'`
(mantiene login) o `--bare` (exige API key).
No hay evidencia medida de calidad de KB para ningún sistema de captura automática en coding agents.

## Resultado de memauto-v1 (2026-12-17)

- Tag local `fabrica/memauto-v1` sobre `86a3fbb`. Evaluador: **16/16**, `mergeable`, sin hallazgos en la
  última ronda (fue una repetición de guiones; la exploración a mano se hizo en la ronda anterior).
  El esquema del evaluador de fábrica 0.8.0 no trae campo «Impresión».
- Qué hace: cada `Stop` guarda un borrador en `<state_dir>/captura/pendientes/` (hechos del journal +
  `last_assistant_message`); `SessionEnd`, o `ociosa_s` (1800 s) sin actividad, lo hace elegible; un
  barrendero desacoplado que lanza cualquier `exo hook` lo apunta en `log/sesiones-<autor>.md` (tier log,
  vía `escribe_append`) y commitea en la KB. `exo captura tasa` mide. Sin LLM, sin credenciales, no toca canon.
- **Uso real** (hecho por el orquestador, no por el evaluador): `claude -p` con Claude Code 2.1.337 sobre un
  repo y una KB temporales, binario del worktree el primero del PATH. La sesión editó y commiteó; llegó
  `SessionEnd` (`reason: "other"`); a los 6 s la KB tenía el commit `log(sesiones): captura automática 8379f7f2`
  con repo, rama, commit, fichero y el cierre del agente. Nadie tecleó nada. 1 de 1.
- **Condición de invalidación** (la imprime `exo captura tasa`, veredicto `invalidada`): sobre ≥20 sesiones
  con trabajo en ≤14 días, tasa (manual+auto)/con_trabajo < 0,80, o más del 30 % de las entradas auto con
  contenido `solo-rutas`. Lo que NO mide: si alguien recupera y usa esas entradas.
- Línea base para comparar: con `[captura] activa = false` el instrumento sigue contando (E9, E11).

### Qué falló por el camino
- Los worktrees del workflow nacen de `origin/main`, que iba por delante del `main` local: T2 y T3 se
  bloquearon hasta mergear `origin/main` en la rama. Comprobar `git fetch` + merge antes del primer build.
- Un arreglador apagó `SessionEnd` en Claude porque el golden congelado no lo trae: 6/16. Un conflicto de
  test se resolvió quitando el comportamiento. Invariante en `.fabrica/arreglos.md`.
- Dos cortes por límite de uso y uno por facturación dejaron el bucle a medias dos veces.
- `replay.guiones_fragiles`: E1 en una ronda (1 de 11 rojos).

### Abierto (primera tarea de la versión siguiente)
- molesto · `rotacion-un-fichero-de-archivo-por-sesion`: al superar 40 KB la bandeja, la rotación deja un fichero de archivo por sesión. Sin reverificar.
- molesto · `cierre-truncado-deja-markdown-sin-cerrar`: el cierre truncado a 2000 B puede dejar markdown abierto. Sin reverificar.
- molesto · `ociosidad-con-reloj-de-pared-salto-atras`: un salto atrás del reloj retrasa la promoción (WSL2: saltos de ~1,9 s medidos).
- La prosa con secretos («la contraseña es …») no se filtra; sí los formatos de `secretos.rs`, PEM, URL con credenciales, Bearer JWT.
- **No hay consolidación al canon**: lo automático queda en tier log. `/distill` sigue siendo manual; lo único que se consolida solo es la rotación. Una sesión de 40 turnos queda resumida por su último mensaje (en 48 de 104 sesiones reales ese turno no tenía ediciones).
- El golden de Claude no trae `SessionEnd`: recapturar con `scripts/smoke-claude.sh` y pasar `captura-cierre` a `Soportado`.

### Decisiones (además de las de arriba)
- Decisión: captura determinista, sin `claude -p` destilador — no hay credenciales ni presupuesto garantizados en máquinas de empresa, y el prior art no trae evidencia de calidad — si está mal, entradas pobres; se ve en `solo-rutas` y en el uso.
- Decisión: una bandeja por autor (`log/sesiones-<autor>.md`) — evita conflictos de merge entre compañeros (E7) — si está mal, N ficheros en `log/`.
- Decisión: la captura viene encendida por defecto — es la tesis: lo opcional no ocurre — si está mal, un equipo ve commits que no pidió; se apaga con `[captura] activa = false` o `EXO_CAPTURA=0`.
- Decisión: engine 0.20.0, plugin 1.38.2, `ENGINE_MIN` se queda en 0.19.0 — con engine viejo el plugin degrada al comportamiento anterior — si está mal, alguien con 0.19.0 cree tener captura y no la tiene (el recordatorio clásico se lo sigue diciendo).
- Decisión: se mergeó `origin/main` (3d941e7) en la rama — sin eso no se podía construir — si está mal, nada: es lo que ya está publicado.

## memauto-v2 — plan (2026-12-17)

- Decisión: v2 NO escribe canon. «Consolidar» pasa a ser derivar y entregar: en cada `SessionStart` exo calcula una vista del repo actual desde las bandejas y la empuja al arranque (≤800 B), conciliada contra git. — campaña M: lo que no se entrega no se usa; no hay evidencia de calidad para consolidación LLM y puede no haber credenciales en empresa — si está mal, el canon sigue sin mejorar solo (los avisos «gate pendiente» siguen ahí) y eso queda para una v3.
- Medido antes de planificar (344 sesiones del autor): 93 % repiten repo en ≤14 días; 87 % tienen una sesión previa con trabajo en ese repo. El solape de ficheros con rutas del repo es 15 % (7 % con lo que cabe en 800 B): «la vista acierta dónde se trabaja después» quedó refutado y fuera de la apuesta; se publica como dato sin veredicto.
- Invalidación de v2: sobre ≥20 sesiones con arranque en ≤14 días, alcance (sesiones que recibieron apuntes / con arranque y entrega activa) < 0,30.

- Lo que la admisión NO cubre: concilia commits (`git log`) y ficheros (bajo la raíz del repo), pero el `cierre` es texto del modelo sin verificar. Con el opt-in `[captura] entrega_cierre`, un cierre con una instrucción sin URL, de una sesión con un commit real, sí se entrega al arranque de la sesión siguiente (llega etiquetado como dato, recortado a su primera línea); la conciliación con git solo quita las palabras de 8 o más caracteres con letras y dígitos que el repo no contiene: no entiende instrucciones ni ve un valor hecho solo de letras. Sin el opt-in, que es el defecto desde la ronda 3, no se entrega ningún cierre. El bucle de arXiv 2505.16067 sigue abierto por la bandeja: acotado a 3 entradas, 14 días y apagable con `[captura] entrega = false` o `EXO_CAPTURA_ENTREGA=0`.
- Decisión: la credencial en prosa se filtra con una regla de dos señales en el único filtro de texto libre (`captura::filtra`): palabra que nombra una credencial + palabra de >=6 caracteres con letras y dígito o símbolo, en la misma línea; la línea cae entera — es lo mínimo que cierra el caso sin LLM y falla hacia cerrado — si está mal, se pierden cierres que hablan de tokens y citan un identificador (medido: 0,19 % de 17.815 líneas de este repo) o se escapa un valor sin palabra que lo nombre; la salida entonces es no entregar el `cierre`, no otra regex.
- Decisión: la regla NO entra en `secretos::escanea` (gate de escritura de la KB y `exo secrets`) — ahí las notas tienen autor y el ruido lo paga quien commitea — si está mal, una nota manual con «la contraseña es …» sigue pasando el pre-commit de la KB como hasta ahora.

## Resultado de memauto-v2 (2026-12-18): construida, SIN etiquetar

- Evaluador: **11/13** en `bc6e4bf` tras agotar las 4 rondas, no `mergeable` (bloqueante de regresión `asunto-de-commit-con-identificador-camelcase-y-digito-desaparece`). Rojos: V3 y V8, reincidentes.
- Después, arreglo del orquestador en `e65f2fa` (fuera del bucle): se retira la regla que causaba el bloqueante y los interruptores fallan en cerrado. **Ese commit no lo ha visto un evaluador**; lo que corrí yo: `cargo test` (0 fallos), clippy, los 13 guiones de v2 (11 verdes; V3 y V8 rojos), los 16 de v1 (16 verdes), `memauto-v1.sh` y su mutante.
- V3 y V8 quedan rojos a propósito: piden el `cierre:` del agente en el bloque de arranque, y en la ronda 3 se decidió no entregar texto del modelo sin verificar. Por la regla de fábrica (mergeable + HEAD = commit evaluado) **no hay tag `fabrica/memauto-v2`**. La versión evaluada sigue siendo `fabrica/memauto-v1`.
- Qué hace v2: cierra los hallazgos a–d de v1 (rotación con histéresis, markdown cerrado, ociosidad monotónica, hitos de la sesión además del último turno) y la identidad de repo en worktrees; en cada `SessionStart` entrega `## Apuntes de sesiones previas en <repo>` (≤800 B: fecha, autor, commits conciliados con `git log`, ficheros que existen bajo la raíz); `exo captura vista`; `exo captura tasa` mide `entrega` (alcance con veredicto, acierto como dato). Engine 0.21.0; el plugin no cambia.
- **Uso real** (orquestador): segunda sesión `claude -p` (2.1.337) en el repo de prueba, sin herramientas. Recibió el bloque (162 B, `entrega-log.jsonl`: entregadas=1) y lo usó: citó `src/calc.py` y `ana` «de una nota automática, sin verificar». El commit ya lo conocía por el snapshot de git que inyecta el harness. 1 de 1.
- **Lo que eso dice de la apuesta**: sin el cierre, el bloque añade sobre lo que el harness ya da solo el autor y los ficheros. El valor marginal de la entrega de v2 es pequeño; el valor estaba en el cierre, que es justo lo que no se puede entregar con garantías.

### Qué falló
- El bucle de arreglos gastó 3 rondas persiguiendo con regex un secreto en prosa libre: cada regla nueva abría un falso positivo peor. Apuesta sin medir «el rediseño converge»: aquí NO convergió (el invariante era del plan: qué texto del modelo se puede repartir).
- T3–T6 volvieron «bloqueado» en la construcción y su trabajo acabó hecho por el arreglador: no existen `e2e/fabrica/memauto-v2.sh` ni su mutante.
- `replay.guiones_fragiles`: V8 (1 de 2 rojos).

### Abierto
- molestos sin arreglar: ruta `.git/config` o `./x` admitida como fichero; bandeja >1 MiB ignorada sin aviso; KB desaparecida apuntada como `sin-apuntes`; el filtro de prosa tira cierres y ficheros legítimos que nombran un token (`token_v2.rs`, 0,19 % de líneas medido); credencial corta o sin nombre en prosa llega a la bandeja (límite declarado).
- El canon sigue sin consolidarse solo. Candidata de v3: que el aviso «gate pendiente» deje de ser un aviso y lance el auto-distill; pide gastar ~10 sesiones reales para validarla.

### Decisiones de v2
- Decisión: no entregar el `cierre` al arranque — es texto del modelo sin libro contra el que conciliarlo (secretos, inyección) y va a sesiones de otras personas — si está mal, la entrega vale poco (medido arriba) y habría que entregarlo con un `[captura] cierre` opt-in por equipo.
- Decisión: interruptores en cerrado (valor raro o `[captura]` con errata = apagado) — quien intenta apagar algo que escribe en un repo compartido no debe quedarse encendido por una errata — si está mal, una errata apaga la captura en silencio; se ve en `exo captura tasa` (razón `desactivada`).
- Decisión: no etiquetar v2 y dejarla en la punta de la rama — no cumple la regla de merge — si está mal, nada: el tag v1 marca lo evaluado.

## Cierre como opt-in (2026-12-18, decisión de Paul: «Entrégalo opt-in»)

- `[captura] entrega_cierre = true` o `EXO_CAPTURA_ENTREGA_CIERRE=1`: el bloque de arranque añade la primera línea del cierre del agente, solo si la entrada tiene un commit que existe en `git log` y el texto no lleva URL. Apagado por defecto; errata o valor raro = apagado.
- Visto correr (orquestador, no evaluador): `cargo test` sin fallos y clippy sin avisos; gates de `scripts/` con 0; guiones de v2 por defecto 11/13 (V3 y V8 rojos, como se esperaba) y V3 y V8 en verde con el opt-in; guiones de v1 16/16; `memauto-v1.sh` OK.
- Uso real: sesión `claude -p` (2.1.337) con el opt-in en el repo de prueba: recibió 268 B (`cierres_admitidos=1`) y citó literalmente el cierre de la sesión anterior, diciendo que venía del hook de SessionStart y que era un dato sin verificar. 1 de 1.
- Sigue sin tag `fabrica/memauto-v2`: ningún evaluador ha visto los commits posteriores a `bc6e4bf`.
- Decisión: el opt-in es global por máquina/KB, no por repo — lo mínimo — si está mal, un equipo con repos de distinta sensibilidad tiene que elegir todo o nada.
- Decisión: los escenarios V3 y V8 (fuera del repo) se enmendaron para pedir el opt-in del cierre antes de sus pasos — sin eso, el bucle intentaría «arreglarlos» encendiendo el cierre por defecto — si está mal, el evaluador está midiendo el opt-in y no el comportamiento por defecto en esos dos; el resto de escenarios cubre el defecto.

## Conciliación del texto del modelo con git (2026-12-18, ronda de arreglo tras la mezcla de main)

- Decisión: del cierre y los hitos, una palabra de 8 o más caracteres con letras y dígitos solo sale si git del repo ya la contiene; si no, `[omitido]` — es la misma compuerta de hechos que ya admite commits y ficheros, y deja de preguntar por la forma — si está mal, se pierden palabras legítimas que el repo no conoce (identificador de un fichero sin `git add`, nombre externo) y `secreto_omitido` sube en `exo captura tasa` sin que haya secreto.
- Decisión: solo ficheros seguidos por git, no los sin seguir — un valor en un fichero suelto del árbol de trabajo no debe servir de coartada — si está mal, las sesiones que acaban sin commitear pierden los identificadores nuevos del cierre; se arregla con `--untracked` en el `git grep` de `Libro::conocidas`.
- Decisión: umbral 8 y «letras y dígitos», sin camelCase ni solo-letras — con menos, se omitirían `sha256`, `python3`, `SessionStart`, `GitHub` — si está mal, un valor corto o solo de letras sigue llegando a la bandeja (límite declarado en `docs/instalacion.md`).
- Decisión (ronda siguiente, enmienda la anterior): la mezcla de `origin/main` (6624486) se sacó de la rama con `git rebase --onto 21c7c52 6624486` — con ella dentro, V12 paso 5 no podía volver a verde, y devolver los ficheros con un commit encima le habría quitado a main `exo:fabrica` al mergear — si está mal, `git reset --hard archivo/memauto-v2-con-mezcla-de-main` (54dc9ab) lo deja como estaba; cuesta además rehacer al abrir el PR la resolución de conflictos de 6624486 (`.fabrica/notas.md`, `.fabrica/arreglos.md`, versiones del plugin).
- Mecanismo (fábrica 0.8.0): mezclar la principal en la rama con la versión ya planificada hace que el evaluador dé por tocados los congelados que trae la mezcla; tres rondas de arreglo gastadas en eso. `campana.md` («Sitúate») lo sigue mandando: al relanzar, NO mezclar hasta el PR. Issue #300.
- Visto correr: lo de esta ronda está en `.fabrica/arreglos.md` (cuatro últimas entradas).
