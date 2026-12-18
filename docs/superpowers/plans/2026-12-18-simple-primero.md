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
- En fabrica: «ambición en el qué, simplicidad en el cómo». El divergente no cambia.
- `mas_simple` nunca va en `cambios` y el script nunca lo aplica: en campaña no se re-planifica.
- Versión del plugin: 1.43.0 → 1.44.0.
- Frases que T3 (`agentes.md`) y T4 (`plan.js`) copian verbatim en el prompt del deductivo:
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

- Ola 1, en paralelo: T1, T2, T3, T4, T5. Ficheros disjuntos y ninguna consume nada de otra: cada una implementa puntos distintos de la spec.

### Task 1: brainstorm y consultor-brief

Puntos 1, 2, 3 y 18 de la spec.

**Files:**
- Modify: `plugins/exo/skills/brainstorm/SKILL.md`
- Modify: `plugins/exo/skills/brainstorm/consultor-brief.md`

**Interfaces:**
- Produces: la regla completa (Global Constraints, las cuatro primeras líneas) en `brainstorm/SKILL.md`, única copia larga.

**Tests:** ninguno

**Verificación:** `grep -c "^YAGNI: quita features innecesarias" plugins/exo/skills/brainstorm/SKILL.md; grep -c "Añade otras si las ves mejores" plugins/exo/skills/brainstorm/consultor-brief.md; grep -c "deja fuera:" plugins/exo/skills/brainstorm/SKILL.md` → antes `1`, `1`, `0`; después `0`, `0`, ≥1; y `bash scripts/check-skill-refs.sh` exit 0.

**Review Focus:**
- La línea 159 (YAGNI) se sustituye por la regla, no se suma.
- La regla va en el párrafo «Enfoques» de § Proceso y en § Tamaño del trabajo (l. 109): la spec la lleva dentro de su parte **Enfoques**.
- Builder check (§ Después del diseño): comprueba si la línea es concreta (nombra un caso dejado fuera) o boilerplate («deja fuera: nada»). Es una comprobación sobre la spec, no una pregunta más al usuario: la ronda única de preguntas sigue intacta.
- `consultor-brief.md` § Opciones (l. 54): el consultor diseña primero su propia opción desde cero, la pone en la nota con su trade-off, después la compara con las del brief y se queda con la mejor aunque sea la suya. No toca el contrato de entrega de l. 74.
- La condición de instrumento o gate (eval frente a flujo diario) está en la regla.

### Task 2: plan y versión

Puntos 4, 5 y 19.

**Files:**
- Modify: `plugins/exo/skills/plan/SKILL.md`
- Modify: `plugins/exo/.claude-plugin/plugin.json`
- Modify: `plugins/exo/.codex-plugin/plugin.json`
- Modify: `.claude-plugin/marketplace.json`

**Interfaces:**
- Produces: `version` 1.44.0 en los tres JSON

**Tests:** ninguno

**Verificación:** `grep -c '"version": "1.44.0"' plugins/exo/.claude-plugin/plugin.json plugins/exo/.codex-plugin/plugin.json .claude-plugin/marketplace.json` → antes `0` en los tres, después `1` en cada uno; `bash scripts/test-versiones.sh` → exit 0; `grep -c "Simple:" plugins/exo/skills/plan/SKILL.md` → antes `0`, después ≥2. (`plugin-bump-gate.sh` no discrimina en esta tarea: la rama aún no toca `plugins/exo/` y hoy da OK; cuenta en el Cierre de ola.)

**Review Focus:**
- § Modo libre, `## Decisiones`: lleva la línea `Simple:`.
- § Self-review del flujo guiado: ítem 6, «¿la spec trae la línea simple y el plan no construye más de lo que esa línea elige?». Los ítems 1-5 no cambian.
- Los tres JSON a la misma versión: `test-versiones.sh` exige plugin == codex == marketplace.

### Task 3: fabrica, texto de los skills

Puntos 6 (SKILL.md y campana.md), 7, 8, 9, 10, 11, 12 y 12b.

**Files:**
- Modify: `plugins/exo/skills/fabrica/SKILL.md`
- Modify: `plugins/exo/skills/fabrica/agentes.md`
- Modify: `plugins/exo/skills/fabrica/campana.md`

**Interfaces:**
- Produces: texto de skills; el prompt del deductivo de `agentes.md` y el del ataque de `plan.js` (Task 4) llevan la misma pregunta, escrita en cada sitio, sin dependencia entre tareas.

**Tests:** ninguno

**Verificación:** `grep -c "apunta" plugins/exo/skills/fabrica/SKILL.md; grep -c "mas_simple" plugins/exo/skills/fabrica/campana.md; bash plugins/exo/scripts/test-fabrica-contrato.sh` → antes ≥1 y `0`; después `0` y ≥1; contrato en PASS.

**Review Focus:**
- «Apunta más alto de lo que la idea pide literalmente…» desaparece de `SKILL.md` § Terreno (l. 48) y de `campana.md` (l. 4-6, partido en dos líneas), sustituido por «ambición en la apuesta, la construcción mínima que la prueba». El divergente no cambia.
- Carril pequeño:
  - paso 2: el brief lleva la línea y, si lo construido es un instrumento, media frase con su coste diario;
  - paso 3: el deductivo no se salta si el brief crea ficheros que no son de test, dependencias, o flags y claves de configuración públicas nuevas; la condición actual de premisas ajenas se mantiene;
  - paso 4: frase de cambios mínimos sin extras no pedidos, que dice que los tests que el brief pide sí se escriben.
- Deductivo de `agentes.md`: las tres frases de Global Constraints (criterio del carril pequeño), verbatim, más «solo con evidencia». Su hallazgo va al informe como Ruling y no cambia el plan. No toques el bloque Límites ni § Evaluador: `test-fabrica-contrato.sh` los compara con los prompts capturados.
- § Informe final y `campana.md` § Al terminar: si se eligió algo mayor que la versión simple, `Ruling: elegí X sobre Y — no basta porque… — coste si está mal`, el primero si es puerta de un sentido; si se eligió la simple, una línea. El `mas_simple` del deductivo va al mismo sitio.
- `campana.md`:
  - paso 3 (l. 59-60): además de `sin_aplicar`, anota `contraste.mas_simple` en `.fabrica/notas.md`. No reflowees la línea del `jq '(.result // .)…'` (l. 54): `chk_cadena` de `test-fabrica-contrato.sh` la busca literal;
  - paso 6: la siguiente apuesta es la más pequeña que prueba algo nuevo.

### Task 4: plan.js, schemas y prompts

Puntos 6 (planner), 13, 14 y 15, con sus tests.

**Files:**
- Modify: `plugins/exo/skills/fabrica/workflows/plan.js`
- Modify: `plugins/exo/scripts/test-fabrica-workflows.sh`

**Interfaces:**
- Produces: `PLAN.required` incluye `'simple'`; `PLAN.properties.simple: { type: 'string' }`, declarado antes de `tareas`
- Produces: `ATAQUE.properties.mas_simple: { type: 'object', properties: { version, pasa_aceptacion_porque, evidencia } }` (strings), fuera de `required`
- Produces: `return.contraste.mas_simple` cuando el ataque lo trae; ausente si no

**Tests:**
- `plan_trae_simple`: el plan que el sandbox genera por defecto (`$TMP/plan-obj.json`) tiene `.result.plan.simple` no vacío. Falla si `simple` no está en `PLAN.required`, porque el sandbox solo rellena los campos de `required`.
- `contraste_lleva_mas_simple`: con un guion inline como `GUION_PLAN_CV`, cuyo deductivo trae `mas_simple: {version:"v", pasa_aceptacion_porque:"p", evidencia:"e"}` y `cambios: []`, el `return` tiene `.contraste.mas_simple.version == "v"`, y `aplicados` y el plan cerrado no cambian. Falla si el campo no se devuelve en `contraste`. Con su mutante, al estilo de los del final del script: quitar la clave de `contraste` en una copia de `plan.js` y ver caer el test.

**Verificación:** `bash plugins/exo/scripts/test-fabrica-workflows.sh` → los dos tests nuevos en FAIL antes del cambio y todo en PASS después; `./scripts/test-plugin.sh` verde.

**Review Focus:**
- Prompt del planner (l. 202): «apunta más alto de lo que la idea pide literalmente» → «ambición en la apuesta, la construcción mínima que la prueba»; «acepta que la versión se tire y se rehaga» se mantiene; los tests y guiones que el plan pide no cuentan como extra.
- La descripción de `simple` en el schema, verbatim de la spec: «la versión más simple que prueba la apuesta, dado lo que `estado` ya tiene; qué deja fuera; por qué no basta si eliges más».
- Prompt del ataque (phase `Atacar`): las tres frases de Global Constraints (criterio de campaña: los escenarios del plan), verbatim. Sin la de destino, un `quitar_tarea` con `comprobado: true` re-planifica.
- La frase nueva va antes de `${LIMITES}`, que sigue siendo la última línea del prompt del deductivo (hoy `plan.js` l. 248): los mutantes de `test-fabrica-workflows.sh` y `test-fabrica-contrato.sh` apuntan a la última línea que empieza por `${LIMITES}`.
- El bucle de cierre (l. 255-285) no lee `mas_simple`.
- Los guiones de sandbox existentes (`GUION_PLAN_CV` y otros) siguen pasando con `simple` en `required`, porque el sandbox no los valida contra el schema. Si alguno compara el plan entero, añadir `simple`.

### Task 5: build.js, ejecutor y arreglo

Puntos 16 y 17.

**Files:**
- Modify: `plugins/exo/skills/fabrica/workflows/build.js`

**Interfaces:**
- Produces: frases nuevas en `briefTarea` y `cierre`

**Tests:** ninguno

**Verificación:** `grep -c "más de lo que la causa exige" plugins/exo/skills/fabrica/workflows/build.js` → antes `0`, después `1`; `bash plugins/exo/scripts/test-fabrica-workflows.sh && bash plugins/exo/scripts/test-fabrica-contrato.sh` → PASS (incluye `limites_ok`).

**Review Focus:**
- `briefTarea` (l. 158, «Decide tú lo que el brief no fija»): frase de cambios mínimos sin extras no pedidos, que dice que el test de `hecho` sí se escribe. No va en `LIMITES_EJECUTOR`, porque ese bloque es de límites de seguridad y lo vigila `limites_ok`.
- `cierre` (l. 367): «el arreglo no añade más de lo que la causa exige», donde «la causa» es la garantía que falta. `cierre` también lo usa el rediseño, que pide un invariante y su test (l. 379-383): la frase no puede contradecirlo.
