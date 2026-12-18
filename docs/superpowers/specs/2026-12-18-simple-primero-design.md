# exo simple primero: frenar el over-engineering de diseño — design

**Fecha:** 2026-12-18 · **Modo:** guiado (brainstorm, diseño aprobado por Paul).
**Issue:** pguerrerolinares/exo#320.
**Entrega:** un PR al plugin (`plugins/exo/`), con subida de `version`.

## Problema

exo frena el over-engineering en el código: el pase de over-engineering del
reviewer de `exo:orchestrate` y el YAGNI de `brainstorm` y `tdd`. No lo frena en
el diseño, es decir, en los mecanismos, instrumentos, gates y evals que se
construyen completos antes de preguntar si bastaba algo simple.

Caso de referencia (#313, #316): la mutación en `review-package`. Se
construyeron delta-kill, muestreo con IC de Wilson, timeouts por mutante,
declaración por plan, protocolo manual, stubs y unas 80 líneas de doctrina. La
pregunta «¿lo usaría alguien a diario?» llegó al final. Acabó apagada por
defecto.

El hueco más grande está en `exo:fabrica`: nadie firma hasta el PR. En
`brainstorm` y `plan` está Paul, que ya valora el over-engineering.

## Principio

La solución simple que cubre el caso común gana, aunque deje casos fuera. Los
casos fuera se nombran, no se resuelven por adelantado. Se complica solo
cuando un caso no cubierto aparece en uso real.

En fabrica: **ambición en el qué, simplicidad en el cómo.** La apuesta puede
ser ambiciosa y no obvia; se construye con lo mínimo que la demuestra. El
divergente sigue siendo el transgresor que apunta alto: es el punto de vista
distinto que interesa conservar.

## La regla

Una línea con cuatro partes:

`Simple: <versión más simple que cubre el caso común> — deja fuera: <casos> — no basta porque: <razón, o «basta»> — se complica cuando: <condición observable>`

- Solo se justifica lo mayor. Si se elige la simple, «no basta porque» es
  «basta».
- Razones válidas para «no basta»: (a) la decisión es cara de revertir
  (puerta de un sentido); (b) el caso no cubierto ya apareció en uso real.
  «Podría pasar» no es razón.
- Si el diseño es un **instrumento o gate** (no una feature), se añade el
  coste de uso diario: quién actúa sobre el hallazgo, minutos por ejecución y
  entorno que exige. Si nadie actuaría a diario, es un **eval** y se declara
  así: fuera del flujo, se corre a demanda.
- «Mínimo» no quita tests: los tests y guiones que el plan pide no cuentan
  como extra.

El texto exacto de la regla vive una vez, en `brainstorm/SKILL.md`; los demás
sitios la reformulan en una o dos frases adaptadas a su lector.

## Cambios

### brainstorm (`plugins/exo/skills/brainstorm/SKILL.md`)

1. Párrafo «Enfoques» del § Proceso y § Tamaño del trabajo (l. 109, parte
   **Enfoques** de la spec): la línea es obligatoria antes de aprobar un
   diseño; en la spec va dentro de la parte **Enfoques**. Incluye la
   condición de instrumento/gate (eval frente a flujo diario).
2. La línea 159 «YAGNI: quita features innecesarias de todo diseño.» se
   sustituye por la regla (no se suma).
3. Builder check (§ Después del diseño): el subagente fresco comprueba además
   si la línea es concreta (nombra un caso dejado fuera) o boilerplate («deja
   fuera: nada»). Es una comprobación sobre la spec, no una pregunta al
   usuario; no rompe la ronda única de preguntas.

### plan (`plugins/exo/skills/plan/SKILL.md`)

4. § Modo libre, `## Decisiones`: lleva la línea.
5. § Self-review (plan guiado): ítem 6, «¿la spec trae la línea simple y el
   plan no construye más de lo que esa línea elige?». En guiado firma un
   humano, así que no es autoverificación ciega.

### fabrica: texto (`plugins/exo/skills/fabrica/`)

6. «Apunta más alto de lo que la idea pide literalmente…» se reescribe como
   «ambición en la apuesta, la construcción mínima que la prueba» en los tres
   sitios: `SKILL.md` § Terreno (l. 48), `campana.md` (l. 4-6, partido en dos líneas) y el prompt del
   planner en `workflows/plan.js` (l. 202). El divergente no cambia.
7. Carril pequeño, paso 2 (brief): lleva la línea; si lo construido es un
   instrumento, media frase con su coste diario.
8. Carril pequeño, paso 3: el deductivo no se salta si el brief crea
   ficheros que no son de test, dependencias, o flags y claves de
   configuración públicas nuevas (además de la condición actual de premisas
   ajenas). En los 20 últimos PRs mergeados, ~30-35 % crea ficheros; los
   fixes no, así que el salto sigue siendo lo común. Es un hecho comprobable en «ficheros previstos», no una
   declaración del autor; si el brief miente, el reviewer ya caza «lo que el
   diff cambia y el brief no nombra».
9. Carril pequeño, paso 4 («Implementa tú»): frase de cambios mínimos, sin
   extras no pedidos; los tests que el brief o el plan piden sí se escriben,
   y la frase lo dice. Es donde «Don't Over-Engineer It» midió el efecto.
10. Deductivo de `agentes.md`: pregunta «¿hay una versión más simple que pase
    esta `## Aceptación`? Solo con evidencia», con excepción explícita a «No lo
    mejores por estilo ni añadas prudencia». Su hallazgo no cambia el plan: va
    al informe como Ruling.
11. § Informe final y `campana.md` § Al terminar: si se eligió algo mayor que
    la versión simple, un `Ruling: elegí X sobre Y — no basta porque… — coste
    si está mal`, el primero si es puerta de un sentido; si se eligió la
    simple, basta una línea. Mismo destino para el `mas_simple` del deductivo.
12b. `campana.md` paso 3 (l. 59-60, «Lee `.contraste`»): además de
    `sin_aplicar`, anota `contraste.mas_simple` en `.fabrica/notas.md` para el
    informe. Sin esto el padre no sabe que existe y no llega al punto 11.
12. `campana.md` paso 6 («Elige tú la siguiente apuesta»): la más pequeña que
    prueba algo nuevo.

### fabrica: Workflows (`plugins/exo/skills/fabrica/workflows/`)

13. `plan.js`, schema `PLAN`: campo `simple` (string) en `required` y en
    `properties` antes de `tareas` (el modelo genera en orden; al final sería
    una justificación a posteriori), descrito
    como «la versión más simple que prueba la apuesta, dado lo que `estado` ya
    tiene; qué deja fuera; por qué no basta si eliges más». Con eso cada
    versión siguiente justifica lo que añade, sin regla aparte.
14. `plan.js`, prompt del ataque (phase `Atacar`): la misma pregunta del punto
    10, con la misma excepción, y dicho expresamente: la versión más simple
    va en `mas_simple`, nunca en `cambios`. Sin esa frase, un deductivo que
    la meta como `quitar_tarea` con `comprobado: true` la aplica el script y
    re-planifica, que es lo cerrado como no.
15. `plan.js`, schema `ATAQUE`: campo opcional `mas_simple: { version,
    pasa_aceptacion_porque, evidencia }`, fuera de `cambios` y de `required`.
    El script no lo aplica (no re-planifica). Se devuelve en `contraste` del
    `return` (hoy solo lleva `mas_debil`, `prueba`, `resultado_prueba`,
    `aplicados`, `sin_aplicar`). Ausente significa «no encontré ninguna».
16. `build.js`, `briefTarea` (l. 158, «Decide tú lo que el brief no fija»):
    frase de cambios mínimos, sin extras no pedidos. Va en `briefTarea`, no
    en `LIMITES_EJECUTOR`: este lleva límites de seguridad y lo vigila
    `limites_ok`; la frase es de alcance, no un límite.
17. `build.js`, `cierre` del arreglo y rediseño (l. 367): «el arreglo no añade
    más de lo que la causa exige». `cierre` también lo usa el rediseño, cuyo
    prompt pide un invariante y su test (l. 379-383): la frase define «la
    causa» como la garantía que falta, para que no choque. Es barato y no se
    apoya en evidencia: SlopCodeBench dice que una guía en el prompt no
    cambia la degradación entre rondas.

### consultor (`plugins/exo/skills/brainstorm/consultor-brief.md`)

18. § Opciones: el consultor diseña primero su propia opción desde cero, la
    pone en la nota con su trade-off y después la compara con las del brief,
    quedándose con la mejor aunque sea la suya. Sustituye «Añade otras si las
    ves mejores», que ancla al consultor en las opciones del orquestador.

### Versión

19. Subir `version` de 1.43.0 a 1.44.0 en los tres ficheros que
    `scripts/test-versiones.sh` exige iguales:
    `plugins/exo/.claude-plugin/plugin.json`,
    `plugins/exo/.codex-plugin/plugin.json` y `.claude-plugin/marketplace.json`.

## Enfoques

`Simple: prosa en los skills y dos campos de schema — deja fuera: comprobar mecánicamente que la línea está y que no es relleno — no basta porque: basta — se complica cuando: ver Invalidación.`

| Enfoque | Qué es | Trade-off | Veredicto |
|---|---|---|---|
| A | Prosa en ~7 sitios + ítems de self-review en todos | Sitios que no existen (el modo libre no tiene self-review) o no tocan diseño; el autor se autoverifica | Descartado |
| B | Texto canónico en un fichero compartido referenciado | Salto de lectura que los subagentes no hacen; la regla son 3 frases | Descartado (se conserva que el texto largo viva solo en brainstorm) |
| C | A + `task-dag --lint` exige `Simple:` | `## Decisiones` no es sección exigida hoy (cambia el contrato, fixtures); presencia ≠ calidad; no cubre brainstorm ni carril pequeño; la issue lo desaconseja | Diferido a la invalidación |
| **D** | Prosa corta + campos `simple`/`mas_simple` en los schemas de campaña + peso en el ojo fresco (deductivo, builder check) | El campo puede rellenarse; carriles pequeño y grande dependen de prosa + deductivo | **Elegido** (propuesta del consultor, ajustada en tres rondas con Paul) |

Decidido en el diálogo:
- En campaña no se re-planifica cuando el deductivo encuentra algo más simple:
  va al informe (Paul). Se añade re-planificación si en 2-3 campañas el
  deductivo marca una versión más simple que habría pasado la aceptación.
- «Ambición en el qué, simplicidad en el cómo»; el divergente conserva su
  papel transgresor (Paul).
- brainstorm y plan conservan builder check e ítem de self-review (Paul).

### Desviación de la issue

La issue pide que «el self-review la compruebe». En modo libre y carril
pequeño no hay self-review del autor que valga: quien comprueba es el
deductivo, un subagente fresco; en brainstorm, el builder check. La
autoverificación del autor es lo que falla (KB: «Una regla que se cita y se
ignora es un comentario»; caso cap anti-rabbit-hole). La invalidación de
abajo dice cuándo esto no basta.

## Prior art

Informes completos en el scratchpad de la sesión; lo que entra:

- **«Don't Over-Engineer It»** (Desai, Wu, Sengamedu, arXiv 2612.04613,
  2026): 14 agentes en SWE-bench Verified; un prompt corto de cambios mínimos
  baja el tamaño del patch un 40 % de media (13/14 modelos, mediana −43 %) sin
  cambio significativo agregado de resolución; sin ficheros de test el recorte
  es −14 %. Su prompt prohíbe añadir tests; esta spec los exime, así que lo
  esperable aquí es del orden del −14 %, no del −40 %. Mide tamaño de patch,
  no diseño. Verificado contra el abstract. → puntos 9 y 16.
- **SlopCodeBench** (arXiv 2603.24755): la guía de calidad en el prompt baja
  la verbosidad inicial hasta un tercio pero no la degradación entre
  checkpoints. Verificado contra el abstract. → por qué el peso está en el
  ojo fresco y no solo en la prosa; el punto 17 es barato pero esta
  evidencia no lo respalda.
- **spec-kit** (MIT): `Complexity Tracking`, columna «Simpler Alternative
  Rejected Because»; solo se rellena si se elige algo mayor. → forma de la
  regla.
- **BMAD**: alcance ahora / después con disparador / nunca. → «deja fuera» y
  «se complica cuando».
- **Fowler (YAGNI)** y **Amazon (puertas de uno y dos sentidos)**: YAGNI solo
  vale si el cambio posterior es barato. → razón (a) válida para «no basta».
- **Tricorder (Google)**: un check entra al flujo si <10 % de falsos
  positivos efectivos (hallazgos sobre los que nadie actúa); lo que no, a
  nightly. **Mutación en Google**: solo líneas cambiadas, en review, 1
  mutante por línea, supresión de improductivos; el coste es atención humana.
  → criterio eval frente a flujo diario.
- **CAOS_Batuta**: la misma columna con lint que falla si está vacía.
  Contraejemplo de C.

No encontrado: estudio que mida una regla de pre-diseño; framework que la
aplique en modo autónomo sin firma.

## Invalidación y medición

Sin telemetría de cumplimiento: el instrumento es leer artefactos reales.

1. **Presencia y contenido.** Tras publicar, leer las 5 primeras specs, planes
   o briefs y puntuar cada línea: con contenido (nombra un caso dejado fuera)
   / boilerplate / ausente. Si 2 o más de 5 son boilerplate o ausentes, se
   añade el lint de presencia (C).
2. **Campaña.** Si el campo `simple` sale de relleno en 2 de 3 campañas, se
   reabre el diseño de campaña.
3. **Re-planificación.** Si en 2-3 campañas el deductivo devuelve un
   `mas_simple` que habría pasado la aceptación, se añade re-planificación.
4. **`mas_simple` llega al informe.** Si en ninguna de las 2 primeras
   campañas aparece `mas_simple` en `.fabrica/notas.md` o en el informe
   cuando el deductivo lo devolvió, el punto 12b no funciona.
5. **Caso de referencia (hecho cuando de la issue).** Después de mergear,
   replay: la spec de la mutación (#313) al planner con la regla. Si sigue
   proponiendo delta-kill o muestreo con Wilson como versión inicial, la regla
   no cumple y se reabre.

## Testing

- Los cambios son prosa y dos campos de schema. `plan.js` se prueba con
  `plugins/exo/scripts/test-fabrica-workflows.sh` (sandbox sin agentes,
  `sandbox.mjs`, en CI). El sandbox rellena las respuestas desde el schema y
  no valida los guiones contra él, así que «se rechaza un plan sin `simple`»
  lo haría el runtime real y no es testeable ahí. Tests en
  `test-fabrica-workflows.sh`:
  - el plan que el sandbox genera por defecto (`plan-obj.json`,
    `.result.plan.simple`) trae `simple`: el sandbox rellena `required`, así
    que falla si `simple` no está en `PLAN.required`;
  - con un guion de ataque inline (como `GUION_PLAN_CV`) que trae
    `mas_simple`, el `return` lo lleva en `contraste.mas_simple`. Con su
    mutación, al estilo de las del final del script: quitar la clave de
    `contraste` y ver caer el test.
- Los checks existentes (`check-skill-refs.sh`, `check-prosa-cli.sh`, el de
  versión del plugin) deben seguir en verde.

## Fuera de alcance

- Revisión de uso de las piezas de fabrica (campaña, divergente, scouts) con
  datos de los informes: subproyecto aparte.
- El reviewer del carril pequeño no tiene pase de over-engineering de código
  (el de `exo:orchestrate` sí): anotar como issue.
- El veredicto `adoptar` de los scouts no lleva el coste de la dependencia:
  anotar como issue.
