# Plan: simple primero — frenar el over-engineering de diseño

> For agentic workers: ejecución con `exo:orchestrate`.

**Goal:** que brainstorm, plan y, sobre todo, fabrica pidan la versión simple antes de aprobar un diseño, y que en fabrica un ojo fresco la compruebe.

**Architecture:** prosa corta en los skills (la regla completa vive solo en `brainstorm/SKILL.md`; el resto la reformula en una o dos frases para su lector) más dos campos de schema en el Workflow de campaña: `simple` obligatorio en `PLAN` y `mas_simple` opcional en `ATAQUE`, devuelto en `contraste` y nunca aplicado por el script. Sin lint.

**Tech Stack:** Markdown (skills), JavaScript de Workflow (`plan.js`, `build.js`), bash + node (`test-fabrica-workflows.sh` con `sandbox.mjs`).

**Spec:** `docs/superpowers/specs/2026-12-18-simple-primero-design.md`

**Global Constraints:**
- Forma de la línea, verbatim: `Simple: <versión más simple que cubre el caso común> — deja fuera: <casos> — no basta porque: <razón, o «basta»> — se complica cuando: <condición observable>`
- Razones válidas para «no basta»: (a) la decisión es cara de revertir (puerta de un sentido); (b) el caso no cubierto ya apareció en uso real. «Podría pasar» no es razón.
- Instrumento o gate: quién actúa sobre el hallazgo, minutos por ejecución, entorno; sin actor diario es un **eval** y se declara así.
- «Mínimo» no quita tests: los tests y guiones que el plan o el brief piden sí se escriben.
- Frase de cambios mínimos (puntos 9 y 16), enumerando los extras: «sin tests, docs, anotaciones de tipo, manejo de errores ni refactor que nadie pidió; los tests que el brief pide sí se escriben».
- En fabrica: «ambición en el qué, simplicidad en el cómo». El divergente no cambia.
- `mas_simple` nunca va en `cambios` y el script nunca lo aplica: en campaña no se re-planifica.
- Versión del plugin: 1.43.0 → 1.44.0.
- Frases que T1 (`agentes.md`) y T2 (`plan.js`) copian verbatim en el prompt del deductivo:
  - excepción: «Esta pregunta no es estilo ni prudencia: respóndela aunque el resto del encargo te pida no mejorar el plan.»
  - destino: «La versión más simple va en `mas_simple`, nunca en `cambios`: no cambia el plan, va al informe.» (en `agentes.md`, «va en tu salida como hallazgo aparte, no en Cambios»).
  - criterio: en el carril pequeño, «¿hay una versión más simple que pase esta `## Aceptación`?»; en campaña, «¿hay una versión más simple que pase los escenarios del plan?».

## Cierre de ola

- `./scripts/test-plugin.sh` → verde = todas las suites `plugins/exo/scripts/test-*.sh` en PASS (incluye `test-fabrica-workflows.sh` y `test-fabrica-contrato.sh`)
- `bash scripts/test-versiones.sh` → exit 0
- `bash scripts/check-skill-refs.sh` → exit 0
- `bash scripts/test-check-prosa-cli.sh` → exit 0
- `BASE=origin/main bash scripts/plugin-bump-gate.sh` → exit 0

## Recursos compartidos

ninguno

## Olas

- Ola 1, en paralelo: T1, T2. T1 es solo prosa de skills (Markdown); T2 solo los Workflows y su test. Ficheros disjuntos; comparten las frases de Global Constraints, que cada una copia verbatim.

### Task 1: prosa de los skills y versión

Puntos 1-12, 12b, 18, 19, 20 y 21 de la spec (el 17 se quitó).

**Files:**
- Modify: `plugins/exo/skills/brainstorm/SKILL.md`
- Modify: `plugins/exo/skills/brainstorm/consultor-brief.md`
- Modify: `plugins/exo/skills/plan/SKILL.md`
- Modify: `plugins/exo/skills/fabrica/SKILL.md`
- Modify: `plugins/exo/skills/fabrica/agentes.md`
- Modify: `plugins/exo/skills/fabrica/campana.md`
- Modify: `plugins/exo/agents/consultor.md`
- Modify: `plugins/exo/.claude-plugin/plugin.json`
- Modify: `plugins/exo/.codex-plugin/plugin.json`
- Modify: `.claude-plugin/marketplace.json`

**Interfaces:**
- Produces: la regla completa (Global Constraints, las cuatro primeras líneas) en `brainstorm/SKILL.md`, única copia larga
- Produces: `version` 1.44.0 en los tres JSON

**Tests:** ninguno

**Verificación:**
- `grep -c "^YAGNI: quita features innecesarias" plugins/exo/skills/brainstorm/SKILL.md; grep -c "Añade otras si las ves mejores" plugins/exo/skills/brainstorm/consultor-brief.md; grep -c "Simple:" plugins/exo/skills/plan/SKILL.md; grep -c "apunta" plugins/exo/skills/fabrica/SKILL.md; grep -c "mas_simple" plugins/exo/skills/fabrica/campana.md` → antes `1 1 0 1 0`, después `0 0 ≥2 0 ≥1`
- `grep -c '"version": "1.44.0"' plugins/exo/.claude-plugin/plugin.json plugins/exo/.codex-plugin/plugin.json .claude-plugin/marketplace.json` → antes `0` en los tres, después `1` en cada uno
- `grep -c '^model: fable' plugins/exo/agents/consultor.md; grep -c 'checklist propio (no dispatch)' plugins/exo/skills/plan/SKILL.md; grep -c 'omítelo para el sonnet por defecto' plugins/exo/skills/brainstorm/consultor-brief.md` → antes `0 1 1`, después `1 0 0`
- `bash scripts/test-versiones.sh && bash scripts/check-skill-refs.sh && bash plugins/exo/scripts/test-fabrica-contrato.sh && bash plugins/exo/scripts/test-reglas-mod.sh` → exit 0 / PASS (el último corre `claude plugin validate`)

**Review Focus:**
- brainstorm: la línea 159 (YAGNI) se sustituye por la regla, no se suma; la regla va en el párrafo «Enfoques» de § Proceso y en § Tamaño del trabajo (l. 109), con la condición de instrumento o gate. Builder check: comprueba si la línea es concreta o boilerplate, sin añadir preguntas al usuario.
- `consultor-brief.md` § Opciones (l. 54): el consultor diseña primero su propia opción desde cero y la compara después; el contrato de entrega (l. 74) no cambia.
- plan: `## Decisiones` del modo libre lleva la línea; § Self-review guiado, ítem 6 «¿la spec trae la línea simple y el plan no construye más de lo que esa línea elige?».
- fabrica:
  - «Apunta más alto…» desaparece de `SKILL.md` § Terreno (l. 48) y de `campana.md` (l. 4-6, partido en dos líneas) → «ambición en la apuesta, la construcción mínima que la prueba»; el divergente no cambia.
  - Carril pequeño: paso 2, la línea en el brief (y media frase con el coste diario si es un instrumento); paso 3, el deductivo no se salta si el brief crea ficheros que no son de test, dependencias, o flags o claves de configuración públicas nuevas; paso 4, la frase de cambios mínimos de Global Constraints.
  - Deductivo de `agentes.md`: las tres frases de Global Constraints (criterio del carril pequeño), más «solo con evidencia». No toques el bloque Límites ni § Evaluador: `test-fabrica-contrato.sh` los compara con los prompts capturados.
  - § Informe final y `campana.md` § Al terminar: si se eligió algo mayor, `Ruling: elegí X sobre Y — no basta porque… — coste si está mal`, el primero si es puerta de un sentido; si se eligió la simple, una línea. El `mas_simple` va al mismo sitio.
  - `campana.md` paso 3 (l. 59-60): anota `contraste.mas_simple` en `.fabrica/notas.md`, sin reflowear la línea del `jq '(.result // .)…'` (l. 54), que `chk_cadena` busca literal. Paso 6: la siguiente apuesta es la más pequeña que prueba algo nuevo.
- Versión: los tres JSON a 1.44.0 (`test-versiones.sh` exige plugin == codex == marketplace).
- Punto 20: en `brainstorm` § Después del diseño (l. 149) desaparece el «Si la spec descansa en hechos comprobables»: en tamaño proyecto, consultor fresco siempre antes del gate de review del usuario; saltarla lo decide el usuario. En `plan` § Self-review y handoff (guiado), tras `--lint` y antes de pedir confirmación, consultor fresco que ejecuta las Verificaciones que no mutan y anota el «antes». El checklist 1-5 sigue.
- Punto 21: `agents/consultor.md` `model: fable`; en `consultor-brief.md` (l. 18-19, 28, 90) `model` solo para bajar a sonnet en consultas baratas y reversibles. Coherente con el punto 18 en el mismo fichero: no lo pises.

### Task 2: Workflows de campaña

Puntos 6 (planner), 13, 14, 15 y 16, con sus tests.

**Files:**
- Modify: `plugins/exo/skills/fabrica/workflows/plan.js`
- Modify: `plugins/exo/skills/fabrica/workflows/build.js`
- Modify: `plugins/exo/scripts/test-fabrica-workflows.sh`

**Interfaces:**
- Produces: `PLAN.required` incluye `'simple'`; `PLAN.properties.simple: { type: 'string' }`, declarado antes de `tareas`
- Produces: `ATAQUE.properties.mas_simple: { type: 'object', properties: { version, pasa_aceptacion_porque, evidencia } }` (strings), fuera de `required`
- Produces: `return.contraste.mas_simple` cuando el ataque lo trae; ausente si no

**Tests:**
- `plan_trae_simple`: el plan que el sandbox genera por defecto (`$TMP/plan-obj.json`) tiene `.result.plan.simple` no vacío. Falla si `simple` no está en `PLAN.required`, porque el sandbox solo rellena los campos de `required`.
- `contraste_lleva_mas_simple`: con un guion inline como `GUION_PLAN_CV`, cuyo deductivo trae `mas_simple: {version:"v", pasa_aceptacion_porque:"p", evidencia:"e"}` y `cambios: []`, el `return` tiene `.contraste.mas_simple.version == "v"` y `aplicados` vacío. Falla si el campo no se devuelve en `contraste`. Con su mutante al estilo de los del final del script: quitar la clave de `contraste` en una copia de `plan.js` y ver caer el test.

**Verificación:** `bash plugins/exo/scripts/test-fabrica-workflows.sh` → los dos tests nuevos en FAIL antes del cambio y todo en PASS después; `grep -c "anotaciones de tipo" plugins/exo/skills/fabrica/workflows/build.js` → antes `0`, después `1`; `bash plugins/exo/scripts/test-fabrica-contrato.sh` → PASS.

**Review Focus:**
- Prompt del planner (`plan.js` l. 202): «apunta más alto de lo que la idea pide literalmente» → «ambición en la apuesta, la construcción mínima que la prueba»; «acepta que la versión se tire y se rehaga» se mantiene; los tests y guiones que el plan pide no cuentan como extra.
- Descripción de `simple` en el schema, verbatim de la spec: «la versión más simple que prueba la apuesta, dado lo que `estado` ya tiene; qué deja fuera; por qué no basta si eliges más».
- Prompt del ataque (phase `Atacar`): las tres frases de Global Constraints (criterio de campaña: los escenarios del plan), verbatim. Sin la de destino, un `quitar_tarea` con `comprobado: true` re-planifica (`plan.js` l. 268). La frase nueva va antes de `${LIMITES}`, que sigue siendo la última línea del prompt del deductivo (hoy l. 248): los mutantes de `test-fabrica-workflows.sh` y `test-fabrica-contrato.sh` apuntan a la última línea que empieza por `${LIMITES}`.
- `build.js` `briefTarea` (l. 158): la frase de cambios mínimos de Global Constraints. No va en `LIMITES_EJECUTOR` (límites de seguridad, vigilado por `limites_ok`). `cierre` (l. 367) no se toca.
- El bucle de cierre de `plan.js` (l. 255-285) no lee `mas_simple`.
