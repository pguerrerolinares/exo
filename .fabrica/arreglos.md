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

# Arreglos (memauto-v2)

## Los apuntes calculados nunca llegaban al agente (V1-V10, V13)
- Falla: `exo captura vista` imprimía el bloque pero el SessionStart no lo traía; no había libro `entrega-log.jsonl` ni objeto `entrega` en `exo captura tasa`; `[captura] entrega` / `EXO_CAPTURA_ENTREGA` no existían.
- Causa: se entregó `apuntes.rs` (cálculo) sin cablearlo: faltaban el fragmento en el hook, el ajuste y el instrumento.
- INVARIANTE: la entrega pasa por `runner::apuntes_arranque`, único sitio que llama a `apuntes::para_sesion` en un hook y que escribe el libro: UNA línea por SessionStart, entregue o no (es el denominador de `tasa`). Texto de bandeja solo por `para_sesion` (filtrado y conciliado).
- Cambio: `Fragmentos.apuntes` (tras el mapa en Claude, tras las reglas en Codex, fuera de los caps), ajuste `captura::ajustes().entrega` (env > config > true), `Asiento.retoma` y `Tasa.entrega` (alcance con veredicto, acierto como dato sin umbral). Engine 0.21.0. `.fabrica/notas.md` dice qué NO cubre la admisión.

## Mutante sin-ociosidad.patch modificado para que aplicara
- Falla: un arreglo anterior reescribió el parche congelado (contexto e índice) porque ya no aplicaba.
- Causa: T1 metió `let ociosa = ...` entre `if b.cerrada {...}` y `let ultimo`, moviendo el contexto del parche.
- INVARIANTE: el parche es el de `bacc03b`, sin tocar; si no aplica, se mueve el producto, no el parche.
- Cambio: parche restaurado y `let ociosa` movido tras `let journal` en `elegible`; `git apply --check` pasa.

## Credencial en prosa: llegaba a la bandeja y de ahí al additionalContext de cada sesión (reincidente)
- Falla: `cierre: la contraseña de staging es Hunter2Secreto99, úsala` en una bandeja salía en el SessionStart de Claude y Codex y en `exo captura vista`. La misma línea, dicha por el agente en su último mensaje, se commiteaba en la KB.
- Causa: el filtro solo conocía formas (`clave=valor`, prefijos, PEM, URL, Bearer); v1 dejó la prosa «fuera de alcance» y v2 empezó a repartir esa prosa. No faltaba una llamada en `apuntes.rs` (ya llamaba a `captura::filtra_texto`): faltaba la regla en el filtro. Además el filtro heredaba de `secretos::escanea` la marca `exo:allow-secret` (una línea marcada pasaba), y `apuntes` recortaba el cierre a 200 caracteres ANTES de filtrarlo (el recorte podía separar el valor de la palabra que lo delata).
- INVARIANTE: ningún texto libre sale de exo (a la bandeja ni al contexto de un agente) sin pasar por `captura::filtra`, y ahí `linea_con_secreto` descarta entera la línea que nombra una credencial y trae un candidato a valor, además de los formatos de `secretos.rs`; la marca `exo:allow-secret` no excusa. En la entrega, el texto de una bandeja solo entra por `apuntes::parsea_bandeja` (y el autor por `lee_entradas`), que filtra cada pieza entera antes de recortarla: una `Entrada` ya está filtrada y más abajo nadie filtra.
- Cambio: `secretos::prosa_con_credencial` (palabra que nombra credencial, es/en + palabra de >=6 caracteres con letras y dígito o símbolo); NO es regla de `escanea`, para no meter ruido en el gate de escritura de la KB. `captura::linea_con_secreto` la suma y cuenta `permitidas`. En `apuntes.rs` el filtro sube a `parsea_bandeja` y se quitan los `limpia_libre` sueltos de `para_sesion` y `calientes`. Tests: `prosa_que_nombra_una_credencial_y_trae_su_valor` (secretos), `filtra_texto_descarta_la_credencial_escrita_en_prosa`, `filtra_texto_no_respeta_la_marca_de_permiso`, `la_credencial_en_prosa_del_cierre_y_de_un_hito_no_llega_a_la_bandeja` (captura), `una_credencial_en_prosa_no_se_entrega_por_ninguna_pieza` (apuntes). Quitar `prosa_con_credencial` de `linea_con_secreto` tumba tres de ellos.
- Lo que NO cubre (es un detector, no una prueba): un valor sin la palabra que lo nombra en su misma línea («usa Hunter2Secreto99 en staging»), uno de menos de 6 caracteres, uno solo de letras («correct-horse-battery») o solo de dígitos. No lo arregles con otra regex por caso: si vuelve a caer, la salida es dejar de entregar el `cierre` (es el único texto del modelo sin verificar que llega al agente).
- Coste medido: sobre 17.815 líneas reales de este repo (asuntos y cuerpos de commit, docs) la regla tira 34 (0,19 %); son líneas que hablan de tokens/claves y citan un identificador con dígitos.

## sin-ociosidad.patch: ya estaba restaurado
- El blob de HEAD es el de `bacc03b` y el del commit del plan `79077a0` (`9de1be9`); `git apply --check` pasa y `memauto-v1-mutante.sh` lo caza. No se tocó en esta ronda.

## Credencial en prosa solo de letras / sin palabra que la nombre: pasaba por captura y entrega (3.ª ronda)
- Falla: `la contraseña de staging es correct-horse-battery, úsala` y `usa Zx9Qw7Lm2k en staging` salían en el SessionStart / `exo captura vista` (vía `cierre:`) y la primera se commiteaba en la bandeja de la KB.
- Causa: la ronda anterior dejó escrito que el detector no garantiza nada sobre prosa y que la salida honesta era dejar de entregar el `cierre`, y se siguió parcheando el detector.
- INVARIANTE (enmendado el 2026-12-18 por decisión de Paul): `apuntes` NO entrega el `cierre:` POR DEFECTO. Solo con el opt-in `entrega_cierre` (`para_sesion(…, con_cierres)`), y entonces con commit conciliado y sin URL. El valor por defecto no se cambia a encendido ni se añaden regex para «hacerlo seguro».
- Cambio: se quita el cierre de `apuntes.rs`. En captura (que sí escribe el cierre en la bandeja) `secretos::prosa_con_credencial` suma `valor_opaco` (>=8 alfanum con mayúscula, minúscula y dígito, aunque la línea no diga qué es) y `frase_de_paso` (con palabra de credencial: >=12 chars, >=2 guiones, solo letras). Sigue siendo un detector: un valor corto o solo de letras sin guiones aún pasa a la bandeja (no a la entrega). Tests: `ni_un_cierre_inocuo_se_entrega`, casos nuevos en `una_credencial_en_prosa_no_se_entrega_por_ninguna_pieza`, `prosa_que_nombra_una_credencial_y_trae_su_valor`, `la_credencial_en_prosa_sin_digitos_o_sin_nombre_tampoco_llega_a_la_bandeja`.

## Rediseño del orquestador tras agotar las 4 rondas (11/13): el filtro oscilaba entre colar prosa y tirar commits
- Falla: la regla `valor_opaco` (>= 8 alfanuméricos con mayúscula, minúscula y dígito) tiraba cualquier asunto de commit con un identificador corriente (`OAuth2Client`, `Sha256Hasher`): la entrada se quedaba sin `commits:`. Bloqueante de regresión.
- Causa: se perseguía con regex un problema que no tiene solución por forma (un secreto en prosa libre), una regla por ronda.
- INVARIANTE: `secretos::prosa_con_credencial` exige SIEMPRE la palabra que nombra la credencial en la misma línea. No hay regla que descarte una línea solo por la forma de una palabra. Lo que no cubre es un límite declarado en `docs/instalacion.md`, no un hallazgo a parchear.
- INVARIANTE: los interruptores fallan en cerrado: valor de entorno no reconocido = apagado; `[captura]` con errata = captura y entrega apagadas (`config::captura_efectiva`).
- Consecuencia asumida: los escenarios V3 y V8 piden el `cierre:` en el bloque de arranque y quedan en rojo A PROPÓSITO: no entregar texto del modelo sin verificar es la decisión de seguridad de la ronda 3. No se «arreglan» reintroduciendo el cierre.

## Cierre en la entrega como opt-in (decisión de Paul, 2026-12-18)
- Por qué: sin el cierre el bloque añade sobre el snapshot de git del harness solo autor y ficheros (medido en una sesión real).
- Cambio: `[captura] entrega_cierre` / `EXO_CAPTURA_ENTREGA_CIERRE` (defecto false; errata o valor raro = false). `para_sesion` recibe `con_cierres`. Test `el_cierre_solo_se_entrega_con_el_opt_in_y_con_commit_real`. Con el opt-in, V3 y V8 pasan.

## Ficheros congelados modificados otra vez (comun.sh, todos.sh, arreglos.md)
- Falla: `memauto-v1/comun.sh` y `todos.sh` llevaban un `realpath`/`cd ../../..` distinto del congelado, y `.fabrica/arreglos.md` había perdido sus líneas INVARIANTE de memauto (el merge con main las dejó solo en `memauto-arreglos.md`).
- Causa: se tocó la medida para que corriera desde el symlink de `~/.fabrica/...` (aba207a) y se resolvió el conflicto de `arreglos.md` a favor de main, que lo usa para otra campaña.
- INVARIANTE: los guiones de `e2e/fabrica/memauto-v1/` son los de 250cc18; fuera del repo se invocan con `EXO_W=<raíz>` (no con `realpath`). `arreglos.md` conserva las líneas INVARIANTE de memauto-v1/v2 de arriba.
- Cambio: `comun.sh`/`todos.sh` restaurados a aba207a^ (E1 y E12 pasan con `todos.sh E1 E12`); `arreglos.md` vuelve al de 21c7c52 y se añade esta entrada. Las INVARIANTE de la campaña exo:fabrica de main (Cierre en lista; versión del plugin, hoy 1.38.3 y no 1.38.0) siguen en git: `git show ca58580:.fabrica/arreglos.md`.

## Valor opaco en prosa: llegaba a la bandeja y, con el opt-in, al arranque de otra sesión (reincidente)
- Falla: Stop con `Renové OAuth2Client. usa Zx9Qw7Lm2k en staging` dejaba el valor commiteado en `log/sesiones-ana.md`; una entrada escrita a mano con commit real y `cierre: usa Zx9Qw7Lm2k en staging` salía en `EXO_CAPTURA_ENTREGA_CIERRE=1 exo captura vista`.
- Causa: todas las rondas preguntaban «¿esto parece un secreto?», y por forma `OAuth2Client` y `Zx9Qw7Lm2k` son lo mismo (por eso el filtro oscilaba entre colar valores y tirar identificadores). La pregunta que sí tiene respuesta es «¿esto lo sabe ya el repo?».
- INVARIANTE: del texto del modelo (cierre, hitos), una palabra de 8 o más caracteres con letras y dígitos solo sale de exo —a la bandeja o al arranque— si git del repo ya la contiene (fichero seguido, ruta seguida, o hash/asunto del historial); si no, queda `[omitido]`. Único sitio: `captura::concilia`, sobre la línea entera y ANTES de recortarla; sin git, o con git vencido, no pasa ninguna.
- Cambio: `captura::{Libro, concilia}`. Al escribir la llaman `compone_entrada` (cierre) y `hitos_de`; al entregar, `apuntes::para_sesion` sobre los cierres admitidos (una sola consulta para los tres, dentro de `plazo`). No toca `secretos.rs` ni `filtra`: no es una regla de forma que tire líneas, y los asuntos de commit y las rutas (hechos) no pasan por aquí. `secreto_omitido` del asiento sale a true cuando se omite algo. Tests: `del_texto_del_modelo_solo_pasan_las_palabras_opacas_que_git_ya_tiene`, `sin_git_que_consultar_ninguna_palabra_opaca_pasa`, `concilia_no_llama_a_git_si_no_hay_nada_que_buscar_y_no_toca_la_prosa` (captura) y `el_cierre_entregado_solo_lleva_las_palabras_opacas_que_git_ya_tiene` (apuntes). Mutación vista: `|| true` en el filtro de `Libro::conocidas` tumba los cuatro.
- Lo que NO cubre, declarado en `docs/instalacion.md`: un valor de menos de 8 caracteres, solo de letras o solo de dígitos, y una instrucción sin URL. No se arregla bajando el umbral ni añadiendo formas (camelCase sin dígitos tiraría `SessionStart`, `GitHub`…): si hace falta más, la salida sigue siendo no repartir el cierre.
- Coste: un identificador que solo está en un fichero nuevo sin `git add`, o un nombre de fuera del repo (`ubuntu2204`), se cambia por `[omitido]`; se pierde la palabra, no la línea ni la entrada. El guion de reproducción del evaluador usa un repo que no contiene `OAuth2Client`: ahí también sale `[omitido]`, y es correcto.

## V4: `.fabrica/notas.md` ya no decía qué NO cubre la admisión
- Falla: `grep -i 'sin URL' .fabrica/notas.md` vacío; V4 con una FALLA.
- Causa: la mezcla de main (6624486) dejó en `notas.md` las notas de la campaña exo:fabrica y movió las de memauto a `memauto-notas.md`.
- Cambio: sección `## memauto-v2` al final de `notas.md` con el límite, puesto al día (el cierre solo sale con el opt-in; la conciliación no entiende instrucciones), y puntero a `memauto-notas.md`. Se añade; no se pisa nada de main.

## Congelados tras mezclar main: el diff contra el tag sigue listando lo que trajo main (reincidente, NO cerrado)
- Falla: V12 (paso 5) y el evaluador dan por tocados `engine/kb-template/core/core-index.md`, `engine/kb-template/learnings/el-consultor-dictamina-el-humano-firma.md` y 14 ficheros de `plugins/exo/skills/`.
- Causa: no los cambió ningún arreglo. Los trajo la mezcla de `origin/main` (6624486, paso «Sitúate» de `campana.md`): `git diff --stat ca58580 HEAD -- plugins/exo/skills engine/kb-template` sale vacío. V12 mide contra el tag `fabrica/memauto-v1`, anterior a esa mezcla.
- NO se devolvieron, a propósito: restaurar los dos de `kb-template` vuelve a poner `exo:libre`, hace caer `plugins/exo/scripts/test-fabrica-contrato.sh` (`contrato_sin_nombre_viejo`, visto) y al mergear la rama revertiría el cambio en main. La otra salida, quitar la mezcla de la rama, reescribe historia y deshace un paso del orquestador: es decisión suya o de Paul. Mientras la mezcla esté, V12 paso 5 no puede salir en verde. Mecanismo: issue #300.
- INVARIANTE: ningún commit de la versión cambia un congelado del plan. Antes de commitear un arreglo, `bash e2e/fabrica/congelados.sh .fabrica/plan-memauto-v2.json` tiene que salir con 0 (`CONGELADOS INTACTOS`). Mide el árbol de trabajo contra el commit que añadió el plan (79077a0) y descuenta solo el fichero idéntico al de una rama mezclada después. Lo que trae una mezcla de main no se «devuelve».
- Cambio: `e2e/fabrica/congelados.sh` (lee `congelados` del plan; de `arreglos.md` comprueba las líneas INVARIANTE que ya tenía). Mutación vista: una línea añadida a `memauto-v1/comun.sh` y una INVARIANTE cambiada dan `CONGELADOS TOCADOS: 2`, exit 1. `comun.sh` y `todos.sh` ya eran los de 250cc18 (`git diff --stat 250cc18 HEAD -- e2e/fabrica/memauto-v1` vacío): no se tocaron.

## Tests de hitos que dependen del reloj de pared
- `con_ediciones_en_el_ultimo_turno_no_hay_hitos` y `los_hitos_ganan_su_sitio_frente_a_commits_y_cierre_largo` (tests/captura.rs) cayeron juntos una vez en esta ronda y pasan al repetirlos: duermen 1100 ms y comparan marcas de tiempo de pared, y este WSL2 salta atrás ~2 s. No se tocaron. Si caen, repite antes de buscar la causa en tu cambio.

## `test-rutas-personales` en rojo (ya estaba; no es de esta ronda)
- `bash scripts/test-rutas-personales.sh` sale con 1 por 13 líneas `"$T/home/.exo…"` de `e2e/fabrica/memauto-v1/` y `memauto-v1.sh` (congelados): el patrón del gate toma `/home/.exo` por ruta personal. No está entre los seis gates de V12, pero CI lo corre. No se arregla tocando los guiones congelados: issue #301.
