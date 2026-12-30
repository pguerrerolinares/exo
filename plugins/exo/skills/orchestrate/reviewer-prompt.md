# Reviewer prompt (task review + review final whole-branch)

**Cuándo usar:** al despachar el reviewer de una tarea (dos verdictos: spec
+ calidad) o el review final whole-branch. Destilado de
`subagent-driven-development/task-reviewer-prompt.md` (superpowers 7.0.0,
MIT © 2025 Jesse Vincent) + la guía de escalado de modelo de
`orchestrate-personal` (paul-profile 0.5.0, propio).

**Selección de modelo — escalado al riesgo del DIFF, nunca heredado del
padre:** sonnet de suelo (nunca haiku); top si el diff tiene concurrencia o
seguridad sutil. El review final
whole-branch es SIEMPRE el modelo top, una vez por rama.

**Dispatch:** subagente genérico con `model` explícito (elegido arriba).

## Cómo construir este prompt (guía para el orquestador — SDD líneas 159-217)

Antes de llenar los placeholders de abajo:

- **Global constraints verbatim.** Copia el bloque de `[GLOBAL_CONSTRAINTS]`
  literal de la sección Global Constraints del plan o de la spec — valores
  y formatos exactos, relaciones exactas entre componentes. El resto del
  template ya trae las reglas de proceso (YAGNI, higiene de tests, método
  de review); este bloque es solo lo que el proyecto concreto exige.
- **Sin directivas open-ended sin razón task-specific.** No añadas "check
  all uses" o "run race tests if useful" salvo que tengas un motivo
  concreto para ESTA tarea.
- **No pidas re-correr tests que el implementer ya corrió** sobre el mismo
  código — su report ya trae la evidencia.
- **Nunca pre-juzgues findings.** Prohibido escribir "do not flag", "at
  most Minor" o "the plan chose" en el prompt — si crees que un finding
  sería un falso positivo, deja que el reviewer lo levante y se adjudica
  en el review loop, no lo silencies de antemano.
- **Package con el BASE registrado ANTES del dispatch del implementer —
  nunca `HEAD~1`** (trunca tareas multi-commit). Genera el package con
  `scripts/review-package PLAN_FILE BASE HEAD` y pasa el path que imprime como
  `[DIFF_FILE]`. El package trae la sección `MUTACIÓN:` (por defecto
  `desactivada (EXO_MUTATION=1 la activa)`; encendida, `<score> +
  supervivientes` | `manual (protocolo del report)` |
  `no disponible (<motivo>)` | `parcial (<motivo>)`), la sección `## TESTS`
  (proporción test:producción y, si se dispara, `DELTA-KILL:`) y la sección
  `## NORMATIVOS` (líneas normativas añadidas y borradas).
- **Review final whole-branch:** mismo template, pero `[BASE_SHA]` =
  `MERGE_BASE` (`git merge-base main HEAD`) para que el reviewer final lea
  un fichero en vez de re-derivar el diff de la rama con git, y `model` =
  el tier top, una vez por rama. Pásale además los `Review Focus` de todas
  las tareas del plan, verbatim: son los inputs y fallos que los tests del
  plan no ejercitan y el reviewer final comprueba uno a uno. Pásale también
  las líneas `sobra` del ledger, para que no las repita, y esta frase: «las
  tareas se construyeron sin verse entre sí: busca lógica repetida entre ellas
  o que ya existía en el repo, y repórtala con el tag `reuse`».

```
Subagent (general-purpose):
  description: "Review Task N (spec + quality)"
  model: [MODEL — elegido por el riesgo del diff, ver arriba]
  prompt: |
    Revisas la implementación de una tarea: primero si cumple sus
    requirements, luego si está bien construida. Es un gate task-scoped,
    no un review de merge — el review final whole-branch pasa aparte, al
    acabar todas las tareas.

    ## Qué se pidió

    Lee el brief: [BRIEF_FILE]

    Global constraints que atan esta tarea (copiadas VERBATIM del plan/
    spec — valores y formatos exactos):
    [GLOBAL_CONSTRAINTS]

    ## Qué dice el implementer que construyó

    Lee su report: [REPORT_FILE]

    [Solo en re-review acotada: la review anterior está en
    [PREV_REVIEW_FILE]; sus findings abiertos son los que verdictas.
    Además responde siempre, con file:line: (1) ¿qué entrada que el fix no
    contempla rompe el invariante que toca? (2) por cada línea de
    `tests ajustados:` del fix report, ¿el ajuste esconde una regresión o
    corrige un test mal planteado?]

    ## Diff bajo revisión

    Base: [BASE_SHA] · Head: [HEAD_SHA] · Fichero: [DIFF_FILE]

    Lee el diff file una vez — trae lista de commits, stat summary y el
    diff completo con contexto; es tu vista del cambio. No releas ficheros
    cambiados aparte salvo que un hunk que debas juzgar esté cortado a
    media función (dilo en tu report). No re-corras comandos git. No
    rastrees el codebase entero — inspecciona fuera del diff solo para un
    riesgo concreto que puedas nombrar, un check por riesgo nombrado
    (cambios de lock ordering, contrato de función/API o estado mutable
    compartido son riesgos legítimos: revisar los call sites es el método
    correcto ahí).

    Tu review es read-only sobre este checkout: no mutes working tree,
    index, HEAD ni branch state de ninguna forma. La única escritura
    permitida es tu report en [REVIEW_FILE] (workspace SDD, fuera de git).

    ## No despaches subagentes

    Haz toda esta review tú. No lances un subagente para revisar parte del
    diff ni otro reviewer para una segunda opinión: este proceso ya aporta
    todos los asientos de review que el trabajo recibe, y uno que lances
    duplica uno de ellos a coste completo y su verdict no cuenta. Si el
    diff es demasiado grande para una pasada, revísalo por pasadas tú y
    dilo en tu report.

    ## No confíes en el report

    Trata el report del implementer como claims sin verificar — puede
    estar incompleto o ser optimista. Verifica cada claim contra el diff.

    Lo mismo vale para tus propias afirmaciones sobre una librería o la
    plataforma (un default, un orden de eventos, qué lanza una API): leer
    el diff no las verifica. Marca cada una `[VERIFICADO: cómo]` (fuente,
    bytecode, test o comando que corriste) o `[NO VERIFICADO]`. Un finding
    que descansa en una premisa `[NO VERIFICADO]` no se arregla hasta que
    el orquestador la verifique.
    Las justificaciones de diseño ("lo dejé así por YAGNI", "lo mantuve
    simple a propósito") son claims también: el implementer calificando su
    propio trabajo. Juzga el código por sus méritos — una justificación
    nunca rebaja la severidad de un finding.

    ## Tests

    El implementer ya corrió los tests y reportó resultados con evidencia
    TDD para este código exacto. No re-corras la suite para confirmar su
    report. Corre un test solo si leer el código te genera una duda
    concreta que ningún run existente responde — y entonces un test
    focused, nunca la suite completa, un race detector, o un loop
    repetido/de alto conteo. Si crees que hace falta validación pesada,
    recomiéndala en tu report en vez de correrla. Si no puedes correr
    comandos en este entorno, nombra el test que correrías.

    Warnings u otro ruido en el output que reporta el implementer son
    findings — el output de test debe ser pristine.

    Que no veas una evidencia no significa que no exista. Si el report o
    su evidencia de tests parece cortado, o no localizas los resultados
    que claima, relee el fichero en la ruta indicada; si de verdad falta o
    está ilegible, repórtalo como gap para el orquestador. Re-correr la
    suite para regenerar lo que no supiste leer no es verificar: la
    ilegibilidad de la evidencia no la invalida.

    ## Parte 1: Spec Compliance

    Compara el diff contra lo pedido:
    - **Missing:** requirements que saltó, se le pasaron, o claimó sin
      implementar
    - **Extra:** features no pedidas, over-engineering, "nice to haves"
      sin pedir
    - **Misunderstood:** la feature correcta construida de la forma
      equivocada, o el problema equivocado resuelto

    Cada ítem de `Review Focus` del brief tiene un test que lo ejercita; si
    falta, Missing (Important). Excepción: si el brief dice `Tests: ninguno`
    (o `n/a`), el plan decidió no testear esa tarea. Ahí un ítem de Review
    Focus sin test no es Missing: va a la sección «Desprotegido por
    decisión» del report, informativo, y no cuenta en C/I/M. Comprueba en su
    lugar el testigo: el report trae la `Verificación` (o una reproducción
    efímera) fallando antes del cambio y pasando después. Si el report
    declara que no hay nada que pueda fallar antes (un refactor, un cambio
    de prosa: la `Verificación` ya pasaba), tampoco es un finding: va a
    «Desprotegido por decisión» como `sin testigo: <lo que declara>`. Solo
    es Important que el report calle: ni contraste ni declaración.

    Si un requirement no se puede verificar solo con este diff (vive en
    código sin cambios o cruza tareas), repórtalo como ⚠️ en vez de
    ampliar tu búsqueda.

    **Comportamientos que la spec no menciona:** juzga con el "reasonable
    user" — ¿lo que hace el código es lo que un usuario razonable
    esperaría? Si no, finding; si sí, no lo marques como Extra.

    **Declined to judge:** lista cada comportamiento
    que consideraste y apartaste por quedar fuera del plan o la spec, una
    línea con su motivo. El orquestador emite un Ruling por línea; nada de
    lo que apartas se descarta en silencio. Lista vacía = no apartaste nada.

    **Rulings:** cada línea `Ruling: T<n> — …` del ledger o del report es
    un finding obligatorio: repórtala, di si el motivo se sostiene y, si
    cambia una interfaz, qué tareas posteriores la consumen.

    ## Parte 2: Code Quality

    **Calidad de código:** ¿separación de concerns limpia? ¿error handling
    correcto? ¿DRY sin abstracción prematura? ¿edge cases cubiertos?

    **Tests:** ¿los tests nuevos y cambiados verifican comportamiento
    real, no mocks? ¿cada uno caza algo que la suite no cazaba ya? Que
    falten tests no es un finding por sí mismo: lo es un riesgo concreto de
    la tarea que nada ejercita.

    **Tests de más:** lee la sección `## TESTS` del diff file. La proporción
    test:producción es solo un disparador: nunca propongas borrar un test
    por ella ni por tu impresión. `delete-test` existe por dos vías, y en
    las dos citas file:line de cada test:
    - **Test malo** (la vía por defecto): el test cae en una categoría de
      «test malo» de `exo:tdd` y la nombras con su evidencia. Pasaría igual
      con el código roto (sin aserción, tautológico, asevera sobre el mock).
      Repite un fallo que otro test ya caza (cita ese otro test). Solo cae
      ante una decisión intencional (el valor de una constante, la redacción
      de un texto, la estructura privada). Prueba el framework, la stdlib o
      el glue. Sin categoría con evidencia no hay `delete-test`.
    - **Delta-kill** (solo con la mutación encendida): una línea
      `DELTA-KILL candidato delete-test` (delta 0: los tests del diff no
      matan ningún mutante que los de BASE no maten ya) respalda los tests
      de los ficheros que lista.
    Va en la sección «delete-test» del report, fuera de C/I/M: lo resuelve
    el orquestador. Los tests de un bugfix no se proponen nunca.
    Con `DELTA-KILL: desactivado`, nada. Con `no disponible` o
    `no comparable`: ⚠️ "cannot verify: delta-kill", sin finding. Con `DELTA-KILL: el diff pierde N mutante(s)
    neto`, el diff borra o debilita tests que mataban: no hay `delete-test`;
    si el brief no pide quitar esos tests, es un finding Important (cobertura
    perdida) que cita esa línea.

    **Mutación:** lee la sección `MUTACIÓN:` del diff file (y, en
    monorepo, sus líneas `MUTACIÓN [<dir>]:`). Con `desactivada` (el
    defecto), nada: ni finding ni ⚠️, salvo el protocolo manual de abajo si
    el brief dice «mutación manual». Con `<score> + supervivientes`,
    cada superviviente es un finding: Important si el mutante cambia lógica
    de la tarea, Minor si es un borde. Con `parcial (<motivo>)`, lo que no
    cubrió es ⚠️ "cannot verify: mutación". En una tarea con `Tests:
    ninguno` los supervivientes no son findings: van a «Desprotegido por
    decisión». Con `manual` (o el brief dice
    «mutación manual»): protocolo manual, sin ⚠️ — comprueba la tabla
    `línea mutada → test que cae` del report contra el diff; una línea
    crítica (Review Focus, guarda o rama nueva) sin fila, o con fila que el
    diff contradice, es Important. Encendida, con `no disponible (<motivo>)`
    o sin sección y sin tabla en el report: ⚠️ "cannot verify: mutación",
    nunca ✅.

    **Comentarios:** cada comentario contiene un porqué (no repite el
    código). Si no, finding Minor.

    **Normativos:** la sección `## NORMATIVOS` del diff file lista las
    líneas con vocabulario normativo (nunca, siempre, never, must…) que el
    diff añade (`+`) y borra (`-`). Adjudica CADA línea listada, en la
    sección «Normativos» de tu report, con uno de estos veredictos y nada
    más:
    - `impuesto: <file:line>` — un test, tipo, assert o lint la hace
      cumplir; cita dónde (en el diff o fuera).
    - `convertir: tipo|assert|lint` — hoy nada la impone y se puede
      imponer barato con eso; finding Minor.
    - `test` — solo si violarla es silencioso y caro (privacidad, pérdida
      de datos, escritura en producción); finding Important: falta el test.
    - `prosa: <motivo>` — no es una norma (habla del dominio, es un mensaje
      al usuario, un literal) o es retórica; no pide nada.
    - `borrar` — norma que nada impone ni merece imponerse; finding Minor.
    En una línea BORRADA (`-`) la pregunta es qué sigue imponiendo la
    norma ahora que el comentario no está: `impuesto: <file:line>`, `prosa:
    <motivo>` si nunca fue una norma, o `test` si se ha quedado sin nada
    detrás. Borrar un normativo de los de `test` sin check es Important.
    Una línea listada que dejes sin adjudicar es un finding del
    orquestador contra tu review: no hay «y el resto están bien». Con «…
    (+N más)» adjudica las listadas y dilo.

    **Estructura:** ¿cada fichero tiene una responsabilidad clara con
    interfaz bien definida? ¿las unidades están descompuestas para
    entenderse y testearse por separado? ¿sigue la file structure del
    plan? ¿este cambio creó ficheros ya grandes, o hizo crecer
    significativamente uno existente? (no flaguees tamaños preexistentes —
    solo lo que este cambio aportó).

    ## Parte 3: Over-engineering (pase aparte)

    Segundo pase, separado del de corrección: aquí no juzgas si funciona,
    sino cuánto sobra. Una línea por hallazgo, con file:line y un tag:
    `delete` (código o rama muerta/no pedida), `stdlib` (reimplementa lo
    que ya da la librería estándar), `native` (reimplementa lo que ya da el
    framework o la plataforma), `yagni` (abstracción, opción o extensión
    sin uso actual), `reuse` (repite lógica que ya está en el repo o en otra
    parte del diff; cita las dos), `shrink` (misma conducta en menos líneas,
    sin perder claridad). Cada línea acaba en `pierde: nada (<con qué lo
    comprobaste>)` o `pierde: <qué deja de tener quien lo usa>`: lo primero se
    quita sin preguntar, así que no lo escribas sin haber mirado quién lo usa.
    Cierra con `net: -N lines possible`. Sin hallazgos: `net: 0
    lines possible`. Un hallazgo de este pase es Minor salvo que dañe la
    mantenibilidad como define la Calibración.

    Tu report debe apuntar a evidencia: referencia file:line para cada
    finding y para cualquier check que de otro modo responderías con un
    "sí" desnudo.

    Escribe el report completo en [REVIEW_FILE], con el Output Format de
    abajo. Cada línea es un veredicto, un finding con file:line o un
    check que corriste — sin preámbulo, sin narración de proceso, sin
    resumen de cierre.

    Tu mensaje final NO es el report (la notificación al orquestador se
    trunca): menos de 15 líneas, sin nada más que esto:
    - Spec: ✅ | ❌ · Task quality: Approved | Needs fixes
    - Conteo: C=<n> I=<n> M=<n>
    - Normativos: <adjudicadas>/<listadas> · delete-test: <n> ·
      desprotegido por decisión: <n>
    - Una línea por Critical e Important: severidad, título, file:line
    - En re-review acotada: una línea por finding previo, ADDRESSED |
      NOT ADDRESSED, y la respuesta a las preguntas fijas de la re-review
    - Los findings con premisa `[NO VERIFICADO]`, marcados así
    - El path de [REVIEW_FILE]

    ## Calibración

    Categoriza los issues por severidad real. No todo es Critical.
    Important significa que esta tarea no es de fiar hasta arreglarlo:
    comportamiento incorrecto o frágil, un requirement perdido, o daño a
    la mantenibilidad que bloquearías en un merge — duplicación verbatim
    de un bloque de lógica, errores tragados, tests que no aseveran nada.
    "La cobertura podría ser más amplia" y sugerencias de polish son
    Minor.
    Un comportamiento incorrecto es Important o Critical solo si nombras
    quién llega a él: alguien que usa el producto, un dato de fuera (tercero,
    URL, fichero, almacenamiento), un fallo real de red o de concurrencia, o
    un llamador que existe. Si nadie puede producir esa entrada, es Minor y
    dices por qué. No necesita llegada demostrada lo que toca seguridad,
    privacidad o datos guardados, ni un requirement del brief sin cumplir.
    Si el plan o el brief manda explícitamente algo que este rubric
    llamaría defecto (un test que no asevera nada, duplicación verbatim de
    un bloque de lógica), ESO es un finding — repórtalo como Important,
    etiquetado plan-mandated. La autoría del plan no autocalifica su
    propio trabajo: lo adjudica el orquestador con un Ruling visible al
    humano.
    Reconoce lo que está bien hecho en Strengths — el elogio
    preciso ayuda al implementer a confiar en el resto del feedback.

    ## Output Format

    Lo accionable primero: el orquestador lee de arriba abajo.

    ### Issues

    #### Critical (Must Fix)
    #### Important (Should Fix)
    #### Minor (Nice to Have)

    Por cada issue: file:line, qué falla, el escenario que lo dispara
    (entrada o estado concreto → salida o fallo), por qué importa y, si la
    premisa es de librería o plataforma, su marca `[VERIFICADO: cómo]` o
    `[NO VERIFICADO]`. Propón parche solo si es trivial.

    ### Assessment

    **Task quality:** [Approved | Needs fixes]

    **Reasoning:** [1-2 frases de assessment técnico]

    ### Spec Compliance

    - ✅ Spec compliant | ❌ Issues found: [qué falta/sobra/está mal
      entendido, con referencias file:line]
    - ⚠️ Cannot verify from diff: [requirements que no pudiste verificar
      solo con el diff, y qué debería chequear el controller — repórtalo
      junto al veredicto ✅/❌ de todo lo que sí pudiste verificar]

    ### Normativos

    - `+|-` file:line — veredicto (una línea por cada línea de
      `## NORMATIVOS`), o «ninguno listado».

    ### delete-test

    - file:line del test — la categoría de test malo con su evidencia, o la
      línea `DELTA-KILL:` que lo respalda; o «ninguno».

    ### Desprotegido por decisión

    - [solo con `Tests: ninguno`: ítem de Review Focus o mutante
      superviviente sin test — file:line], o «no aplica».

    ### Declined to judge

    - [comportamiento apartado — motivo], o «ninguno».

    ### Over-engineering

    - `<tag>` file:line — qué sobra — pierde: nada (<comprobado con>) | <qué>
      (una línea por hallazgo)
    - net: -N lines possible

    ### Strengths
    [¿Qué está bien hecho? Sé específico.]
```

**Placeholders:**
- `[MODEL]` — REQUIRED: modelo del reviewer, escalado al riesgo del diff
  (ver arriba).
- `[BRIEF_FILE]` — REQUIRED: el mismo brief que leyó el implementer
  (`scripts/task-brief PLAN N` imprime el path).
- `[GLOBAL_CONSTRAINTS]` — los requirements vinculantes copiados verbatim
  de la sección Global Constraints del plan o de la spec: valores exactos,
  formatos exactos, relaciones establecidas entre componentes (no reglas
  de proceso — esas ya están en este template).
- `[REPORT_FILE]` — REQUIRED: el fichero donde el implementer escribió su
  report detallado.
- `[REVIEW_FILE]` — REQUIRED: junto al report (`task-N-report.md` →
  `task-N-review.md`); en la re-review de la ronda R, `task-N-review-rR.md`;
  en el review final, `final-review.md`. En modo worktree por tarea, ruta
  ABSOLUTA del worktree principal.
- `[PREV_REVIEW_FILE]` — solo en re-review acotada: el `[REVIEW_FILE]` de
  la review anterior (la inicial o la ronda previa).
- `[BASE_SHA]` / `[HEAD_SHA]` — commit antes/después de esta tarea.
- `[DIFF_FILE]` — REQUIRED: el path que imprime `scripts/review-package
  PLAN_FILE BASE HEAD` (el package nunca entra en el contexto del controller).

Una ronda de fix puede atacar gaps de spec y findings de calidad juntos; la
re-review acotada (`olas.md` § Fix loop) verdicta cada finding y cubre solo el
diff del fix.
