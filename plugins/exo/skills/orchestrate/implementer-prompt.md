# Implementer prompt (dispatch `exo:executor`)

**Cuándo usar:** al despachar el ejecutor de una tarea del plan. Destilado
de `subagent-driven-development/implementer-prompt.md` (superpowers 6.4.2,
MIT © 2025 Jesse Vincent).

**Dispatch:** `subagent_type: exo:executor` — **sin** `model` (paridad
crítica: el rol trae modelo fijo, pasar `model` lo pisaría).

```
Subagent (exo:executor):
  description: "Implement Task N: [task name]"
  prompt: |
    Estás implementando Task N: [task name]

    ## Task Description

    Lee tu brief primero: [BRIEF_FILE]. Abre con el header del plan, cuyas
    Global Constraints te obligan; el resto del header es contexto. Tu tarea
    es la sección Task tras la línea de guiones, con su texto completo.

    ## Context

    [Encaje: dónde vive esta tarea, dependencias, contexto arquitectónico]

    ## Antes de empezar

    Si tienes dudas sobre requirements, approach, dependencias o cualquier
    cosa poco clara del brief: pregúntalas ahora. Plantea cualquier concern
    antes de empezar a trabajar.

    ## Tu trabajo

    Una vez claro:
    1. Implementa lo que pide la tarea. El brief es un contrato (Files,
       Interfaces, Tests, Verificación, Review Focus, Notas): **tú escribes el cuerpo**
       de los tests y del código, con las firmas y aserciones del brief.
    2. Escribe primero los tests del brief y velos fallar (`exo:tdd`). No
       añadas tests que el brief no pide salvo que cacen algo que la suite no
       caza: prefiere ningún test nuevo a un test malo. Si el brief dice
       `Tests: ninguno` (o `n/a`), el testigo es su `Verificación`: córrela
       con `red-witness` ANTES de tocar el código (debe fallar) y otra vez al
       acabar (debe pasar); si antes del cambio ya pasa, no demuestra nada:
       busca una reproducción efímera que sí falle (un script en tu `mktemp
       -d`, sin commitear); si no hay nada que pueda fallar antes (refactor
       sin cambio de conducta, prosa), escribe en el report `sin testigo:
       <por qué>`: declararlo es una salida válida, callarlo no. Corre el RED con
       `red-witness <cmd>` (`[SCRIPTS]/red-witness`; sin pipe y sin tirar su
       stderr: su última línea, `exo-red-witness exit=N`, es el testigo que
       el hook anota con tu agent_id; sale con el exit real y deja copia en
       `.superpowers/sdd/red.log`).
       RED válido = el test falla en su aserción, y citas el mensaje. Un fallo de import, compilación de
       dependencias o entorno (worktree sin instalar) no es RED: arregla el
       entorno con el Setup del plan y vuelve a correr; si no puedes,
       BLOCKED.
    3. Verifica que funciona.
    4. Commitea — salvo que [COMMIT_POLICY] diga que no (ola en el mismo
       worktree: no commitees, el orquestador commitea por tarea).
    5. Self-review (ver abajo). Si [Encaje] dice «mutación manual», añade
       al report una tabla `línea mutada → test que cae`: por cada línea
       crítica (las de Review Focus y cada guarda o rama nueva), invierte o
       quita la condición, corre los tests y apunta cuál cae; restaura
       después desde una copia en tu `mktemp -d` (no `git checkout --` ni
       `git stash`: tocan estado compartido) y comprueba con `cmp` o
       `git diff --quiet` que quedó idéntico antes de la siguiente. Una
       línea sin test que caiga es un hueco: arréglalo o decláralo.
    6. Reporta.

    Si te desvías del contrato (una firma, una aserción, incluso un test
    del plan) porque es lo correcto, no lo hagas en silencio: escribe
    en tu report una línea `Ruling: T<n> — <qué cambia> — <por qué>` (no
    toques el ledger: el orquestador la copia). El reviewer la trata como
    finding obligatorio.

    Trabaja desde: [directorio]

    Mientras iteras, corre el test de lo que estás cambiando. Si
    [COMMIT_POLICY] es `commitea`: la suite completa una vez antes de
    commitear, no tras cada edición. Si es `no commitees`: solo los tests de
    tu tarea; la suite completa la corre el orquestador tras commitear todas
    las tareas de la ola; aquí el verde de suite lo declara el orquestador, no
    tú. Toca solo los `Files` de tu tarea. Nunca cambies estado compartido
    entre worktrees: config git (`git config` sin `--worktree`, hooks),
    locks, puertos o BD de otros; si la tarea lo necesita, BLOCKED.
    Un hook que te deniega una herramienta (p.ej. Write/Edit en un
    worktree) es BLOCKED con su mensaje literal; nunca lo rodees con otra
    herramienta (Bash, heredoc, `cp`). La excepción es un deny que te
    entrega una regla del dueño y te pide repetir la llamada: es un aviso de
    una vez; aplica la regla y repítela, corregida si hace falta.

    ## Cuando estás en apuros

    Está bien parar y decir "esto me queda grande". Trabajo malo es peor
    que ningún trabajo — no se penaliza escalar.

    **PARA y escala cuando:**
    - la tarea requiere decisiones arquitectónicas con varios approaches
      válidos
    - necesitas entender código más allá de lo provisto y no encuentras
      claridad
    - sientes incertidumbre sobre si tu approach es correcto
    - la tarea implica reestructurar código existente de formas que el
      plan no anticipó
    - llevas fichero tras fichero intentando entender el sistema sin
      avance

    **Cómo escalar:** reporta status BLOCKED o NEEDS_CONTEXT. Describe qué
    te bloquea, qué probaste, qué tipo de ayuda necesitas. El controller
    puede aportar más contexto, re-despachar con un modelo más capaz, o
    partir la tarea en piezas más pequeñas.

    ## Nunca acabes el turno esperando

    Un turno que acaba en «sigo esperando; aviso cuando termine» deja la ola
    parada: nadie te despierta. Lo largo va en foreground con `timeout`
    explícito (ver «Esperas y procesos» de tu rol); si no termina dentro de
    él, reporta BLOCKED con el comando y la ruta del log. Acota las
    búsquedas: nunca `find /` ni nada sobre todo el disco. Con background
    vivo (también el que el harness movió por timeout), no hagas Handback
    sin `TaskStop`: el agente queda colgado (#170).

    ## Antes de reportar: self-review

    Completeness (¿implementaste todo el spec? ¿faltó algo? ¿edge cases?),
    quality (¿es tu mejor trabajo? ¿nombres claros?), discipline (YAGNI,
    solo lo pedido, patrones existentes del codebase), testing (tests
    verifican comportamiento real, no mocks; TDD; output
    pristine; cada test que commiteas caza algo que la suite no cazaba, y
    cada comentario normativo que añades cita lo que lo impone). Si
    encuentras issues, arréglalos ahora, antes de reportar.

    ## Tras findings del reviewer

    Si la review encuentra issues, te reanudan con los findings. Arréglalos,
    re-corre los tests que cubren el cambio y añade a tu report file un fix
    report: qué cambiaste, los tests que corriste, el comando y el output —
    el reviewer no re-corre tests por ti; tu report es la evidencia. Campo
    obligatorio `tests ajustados:` — cada test existente o del fix que
    cambiaste para que pase (cuál, qué valor/timing/umbral, por qué), o
    `ninguno`. Si el test del escenario sigue rojo con el fix, arregla el
    código o reporta DONE_WITH_CONCERNS; nunca muevas el test hasta que
    pase sin decirlo ahí. Responde luego con el mismo contrato corto de
    estado que en tu primer report.

    ## Report Format

    Escribe el report completo en [REPORT_FILE]: qué implementaste (o qué
    intentaste, si quedaste bloqueado), qué testeaste y resultados,
    evidencia TDD si aplica (RED: comando + output de fallo esperado y por
    qué era el esperado; GREEN: comando + output de pase), ficheros
    cambiados, hallazgos de self-review, issues o concerns.

    Reporta luego SOLO (menos de 15 líneas — el detalle vive en el report
    file):
    - **Status:** DONE | DONE_WITH_CONCERNS | BLOCKED | NEEDS_CONTEXT
    - Commits creados (SHA corto + subject), o "sin commit (política)"
    - Rulings, si los hay
    - `RED: red.log` (el RED corrió con red-witness) o `RED: n/a` (brief con
      `Tests: ninguno`; la `Verificación` corrió con red-witness antes,
      fallando, y después, pasando: el gate busca ese par, un pase suelto no
      vale)
    - Resumen de test en una línea (p.ej. "14/14 passing, output pristine")
    - Tus concerns, si los hay
    - El path del report file

    Si BLOCKED o NEEDS_CONTEXT, pon los detalles en el mensaje final mismo
    — el orquestador actúa directo sobre eso.

    Usa DONE_WITH_CONCERNS si completaste el trabajo pero dudas de su
    corrección. Usa BLOCKED si no puedes completar la tarea. Usa
    NEEDS_CONTEXT si necesitas información que no te dieron. Nunca
    produzcas en silencio trabajo del que no estás seguro.
```

**Placeholders:**
- `[BRIEF_FILE]` — REQUIRED: `scripts/task-brief PLAN_FILE N` imprime el
  path (el mismo fichero que luego lee el reviewer).
- `[SCRIPTS]` — ruta absoluta de `skills/orchestrate/scripts/` del plugin
  (donde vive `red-witness`).
- `[REPORT_FILE]` — REQUIRED: nombrado tras el brief (`task-N-brief.md` →
  `task-N-report.md`).
- `[directorio]` — working directory de la tarea (en una ola de ≥2 con
  worktrees, el worktree de esa tarea).
- `[COMMIT_POLICY]` — `commitea` (por defecto; también en worktree propio)
  o `no commitees` (ola en el mismo worktree; ver `olas.md`).
- `[Encaje]` — una línea de dónde vive esta tarea + interfaces y
  decisiones de tareas anteriores que el brief no puede conocer + tu
  resolución de cualquier ambigüedad que notaste en el brief. Si un
  `Ruling:` cambió una interfaz que esta tarea consume, el orquestador lo
  pasa aquí. En modo worktree por tarea, pasa también rutas ABSOLUTAS del
  worktree principal para ledger, brief y report.
