---
name: orchestrate
description: Ejecuta planes de implementación multi-tarea: orquestador padre que despacha un ejecutor fresco por tarea, review en dos etapas (spec + calidad) por tarea y review final whole-branch, con ledger durable. Usa para features, refactors o backlogs de tareas independientes.
---

# orchestrate

Orquestador padre: ejecutor fresco por tarea, contexto aislado (nunca
hereda la sesión); el padre valida y decide, los hijos implementan.
Narración: el mensaje de ola es la salida literal de `wave-close` más los
Rulings de la ola; nada por transición de tarea. Cualquier otro cierre de turno
con el ledger vivo, una línea. Una notificación que no cambia el estado
(duplicada, idle sin novedad) no se contesta. El ledger y los resultados llevan
el resto.

Rule and continue destilado de `subagent-driven-development/SKILL.md`
(superpowers 7.1.0, MIT © 2025 Jesse Vincent).

## PARIDAD CRÍTICA — no negociable

`subagent_type: exo:executor`, **nunca** `general-purpose`, **sin**
`model` (el rol lo trae fijo — pasarlo lo pisaría). Si se pierde, reflex
v2 se desenchufa sin síntoma.

## Pre-flight y ejecución

Revisión crítica del plan + pre-flight de conflictos/mandatos-vs-rubric ⇒
un Ruling por hallazgo ANTES de empezar (incluye todo `DAG: error`,
`olas.md`). El pre-flight lleva una fila por tarea, el checker
`puede-caer`/`no-cae` por test, la fila de recursos compartidos y copia
`## Cierre de ola` al ledger (`olas.md`). Recon: refs del plan
contra el código real. Si el plan nombra una Spec, léela también: es la
autoridad de la que el plan argumenta y los conflictos internos del plan se
resuelven contra ella; sin spec alcanzable ⇒ nota en el ledger (los Rulings
sin ella son provisionales). Workspace por plan: arranca con
`scripts/sdd-workspace PLAN` (imprime su dir bajo `.superpowers/sdd/`; un marcador `plan-path` evita que dos planes del mismo nombre lo compartan,
git-ignored; ahí viven ledger, briefs, reports y packages; el de otro plan
no se lee ni se escribe). Ledger (`<workspace>/progress.md`): nunca
re-despaches tareas completas. Su primera línea es
`# SDD ledger — plan: <ruta del plan>`; si nombra otro plan (o es el
`.superpowers/sdd/progress.md` plano antiguo) es progreso AJENO: déjalo y
empieza el tuyo limpio. Sin check-ins entre tareas. Un plan en marcha no espera a un humano:
conflicto, ambigüedad, defecto del plan o tope que pedirías exceder ⇒ decide
(la spec manda, el plan la argumenta) y ledgeriza
`Ruling: <decisión> — <porqué> — <coste si está mal>`; un Ruling errado
cuesta retrabajo visible y reversible, una sesión parada cuesta el día. PARA
y pregunta SOLO ante: operación irreversible o destructiva; acción sensible
de seguridad; efecto fuera del worktree que las normas mandan preguntar
(merge, push a rama compartida, publicar); plan tan roto que todo camino es
adivinar.

## Modo libre

Si el header del plan lleva `**Modo:** libre` (carril grande sin Workflow de
`exo:factory`), nadie firma hasta el PR y cambia esto; lo demás vale igual:

- **Pre-flight:** `task-dag --lint`, `task-dag` y un Ruling por cada `DAG:
  error` y por cada recurso compartido entre tareas de una misma ola. Sin
  tabla por tarea ni checker `puede-caer`/`no-cae`. `wave-close` toma los
  comandos de `## Cierre de ola` del plan si el ledger no los trae.
- **En paralelo por defecto:** todas las tareas de la ola en un mensaje, un
  worktree por tarea. En ese mismo mensaje, adelanta las de olas posteriores
  que `scripts/task-brief --adelanta PLAN N` acepte (dependen solo de una
  interfaz ya fijada en el plan y no comparten ficheros con ninguna
  anterior). Una tarea adelantada se revisa en cuanto da DONE y se mergea
  tras el cierre verde de la ola de la que depende; si un `Ruling:` cambió
  la interfaz que consume, va a fix con ese Ruling. Package + reviewer en
  cuanto cada tarea termina, sin esperar a las demás.
- **Narración:** nada por tarea ni por ola; el informe va al final. Si el
  usuario está mirando y pregunta, se le contesta; y con tareas de fondo
  vivas el cron de `despertar.md` sigue haciendo falta (`sdd-wake-guard.sh`
  lo exige igual).
- **Fix loop:** dos rondas sobre los mismos findings; un defecto nuevo y
  distinto que aparece en la re-review abre su propia cuenta. Toda ronda
  acaba en re-review del reviewer, no en una comprobación tuya. Sin
  converger, un executor fresco en un modelo mayor rehace la tarea desde el
  brief, con el report y el review como «lo que falló»; lo que quede se
  adjudica como en el breaker (`olas.md`).
- **Plan-mandated:** Ruling y sigues, sin `PR-pendiente`. Sin `Métricas
  manuales:`. La mutación va apagada por defecto
  (`olas.md` § Mutación); sin `## Mutación` en el plan no se pide tabla manual.
- **Paradas:** solo las de `exo:factory` § «Pide aprobación antes de». Lo que
  bloqueen queda en `Pendiente humano:` y el resto sigue. Los checkpoints
  humanos del final de este skill no aplican.
- **Cierre:** la review final whole-branch y el evaluador (abajo) se
  despachan a la vez. Sus findings y fallos van juntos a la única ola
  de arreglos finales. «Rulings I made» incluye los `Ruling:` de `## Decisiones` del
  plan. Rama: PR, o merge según `exo:factory`; sin PR, `close --no-ci
  "<motivo>"`. La red line de main/master de abajo cede solo en ese caso
  (repo personal del usuario o merge pedido por él); en cualquier otro repo
  sigue entera.

## Evaluador (con `## Aceptación` en el plan, en cualquier modo)

Un plan que trae `## Aceptación` se cierra con un evaluador que no construyó
nada (`../factory/agentes.md` § Evaluador): arranca el producto y recorre los
escenarios. Va tras la review final (en modo libre, a la vez). Los escenarios
que fallan son findings del final: entran en su única ola de arreglos y el
evaluador repasa después solo esos. Su `pasan/total` va en el mensaje final
y en el PR. En el flujo guiado va antes de los gates humanos: el humano
prueba una build ya recorrida.

## Dispatch y modelo

Una tarea por dispatch: encaje + brief (fuente de verdad) + interfaces
previas + tu resolución de ambigüedad. Handoffs como FICHEROS
(`implementer-prompt.md`, `scripts/{task-brief,review-package,
sdd-workspace,task-dag}`), nunca pegados. Los scripts se invocan por su
ruta absoluta, desde el working tree en el que ejecutas (workspace y commits
son de ese repo; `-C DIR` antes de los argumentos de `task-brief`, `review-package` y
`sdd-workspace` actúa como `git -C`, sin prefijo `cd`). Contexto de KB: lo inyecta el hook SubagentStart
(`scripts/subagent-inject.sh`); en el brief, punteros solo como rutas de
fichero; sin KB ⇒ aviso visible, nunca bloquear. Brief completeness:
delta de tácitos + blindspot pass barato si no es trivial. Delegate by
default. `model` explícito SIEMPRE (salvo rol fijo):
haiku = transcripción, sonnet = juicio, top = review final + la
orquestación, una vez por rama; reviewer por tarea: sonnet de suelo, top si
el DIFF tiene concurrencia o seguridad sutil, nunca haiku; turn-count >
token-price.

## Estados, reviewer y review

DONE → package + reviewer. DONE_WITH_CONCERNS → lee concerns antes de
seguir. NEEDS_CONTEXT → aporta y re-despacha. BLOCKED → más contexto /
modelo mayor / partir la tarea / Ruling sobre el plan y re-dispatch con el
Ruling en el brief — nunca retry sin cambiar nada.
Idle sin report y con texto de espera («sigo esperando…») = BLOCKED:
verifica el artefacto (mtime, `git log`) y reanuda con SendMessage; nunca
contestes «espero». El aviso de una tarea de fondo de un teammate idle no
te despierta: antes de cerrar turno con algo vivo fuera de tus manos, arma
un `CronCreate` one-shot a +N ≤ 20 min que siga `despertar.md` (el hook
`sdd-wake-guard.sh` te lo exige si se te olvida).
Las `## Reglas duras` del repo llegan inyectadas (SubagentStart) a `exo:executor`, `general-purpose` y `claude`: no las copies al brief; sí a otros tipos.
Reviewer (`reviewer-prompt.md`): constraints verbatim, sin directivas
open-ended, sin re-pedir tests ya corridos, nunca pre-juzgar findings, BASE
registrado antes del dispatch (nunca `HEAD~1`). Dos verdictos + pase de
over-engineering por tarea; final con `MERGE_BASE`. El reviewer escribe el report en `task-N-review.md` y devuelve <15 líneas (veredictos, C/I/M, Critical/Important con file:line, ruta). Los ⚠️ "cannot verify" y las líneas «Declined to judge» las resuelve el orquestador (Ruling, `olas.md`); el final recibe los `Review Focus` del plan.
Tres salidas del reviewer que no son C/I/M y resuelves tú (`olas.md` § Poda): `delete-test`, «Normativos» y «Desprotegido por decisión».
Finding con premisa de librería/plataforma `[NO VERIFICADO]` ⇒ no entra en un fix sin un comando que la verifique (tú o un haiku); fix brief = escenario reproducible, no la receta (`olas.md`).
MUTACIÓN va apagada por defecto; encendida y sin score (`no disponible`/`parcial`), al ledger: `olas.md`. Fixes
para Critical/Important; Minor al ledger, triaje en el final. Fix loop (máx 5 rondas por tarea,
resume del executor, re-review acotada, breaker con adjudicación): `olas.md`.
Plan-mandated o conflicto con el plan ⇒ lo decide el orquestador con un
Ruling ledgerizado antes de actuar (sin descartar el finding por estar
mandado, sin fix contra el plan sin Ruling). Si equivocarse cuesta caro,
añade `PR-pendiente` al Ruling: sale en «Rulings I made» y en el PR para que
lo vea el humano, sin parar la ola. Única regla de plan-mandated; `olas.md`
remite aquí.
Inline del padre, lista cerrada: comentario, doc, formato y rename sin
cambio de comportamiento. Todo lo demás va a fix dispatch con re-review, o
lleva un Ruling `inline — <qué> — <por qué no fue a dispatch>`; también tras
la review final limpia. Todo fix dispatch re-corre sus tests. Findings del final, fallos del evaluador y lo que sobra ⇒
una sola ola de arreglos, un executor por grupo de ficheros disjuntos (`olas.md`
§ Arreglos finales; una re-review, sin segunda ola).

## Olas

Antes del pre-flight corre `scripts/task-dag --lint PLAN`: exit 4 bloquea
(el plan vuelve a `exo:plan`). Calcula con `scripts/task-dag PLAN` (a mano solo
con exit 2); `avisos` ⇒
ledger. Ola de ≥2 ⇒ un worktree por tarea en `<workspace>/worktrees/` (nunca
bajo `.claude/worktrees/`), todos los dispatches en un
mensaje; resto en `olas.md`. Ambiguo ⇒ secuencial. No paralelices ante fallos relacionados,
estado completo necesario, debugging exploratorio ni estado compartido
(salvo modo mismo-worktree con `Files` disjuntos).

## Ledger, validación y red lines

`Task N: complete (commits …)` al cerrar; tras compaction manda el ledger +
`git log`. El hijo se auto-revisa, el padre valida SIEMPRE — nunca
auto-aprobar inline. Review final limpia y sus fixes integrados ⇒ ANTES de borrar, junta TODA
línea `Ruling:` del ledger en tu mensaje final bajo «Rulings I made» (orden
cronológico, cada una con su coste si está mal): es lo único que lleva al
humano las decisiones tomadas por él. Igual con cada línea `minor (deferred)`, bajo «Deferred minors»: ni los Rulings ni los minors diferidos están en git, y `git clean -fdx` o `close` se llevan el workspace (de las tareas completas queda `git log`). Sácalas con `scripts/rulings-collect
<workspace>/progress.md` (numeradas, `PR-pendiente` marcadas con ⚠) y pégalas
también en el cuerpo del PR. Luego `scripts/sdd-workspace close PLAN` (se niega con exit 1 si la última ola no
tiene `Ola K: cierre — verde` de `wave-close` (`olas.md`), y también si el CI del PR de la
rama no está verde: un CI rojo o pendiente es hallazgo tardío con el ledger vivo,
fix dispatch + re-review; `--no-ci MOTIVO` solo si no hay PR ni CI, y queda en el ledger): archiva
ledger y `final-review.md` fuera del repo, quita worktrees y ramas `task/*` ya
integrados (sin `--force`) y borra solo el workspace de ese plan. Exit 1 =
quedó algo sin integrar o sucio: lo dices, no lo fuerzas. Nunca `rm -rf` a mano.
Número que no cuadra ⇒ recon antes de racionalizar.
Gates humanos visibles. PR con review o fix en vuelo ⇒ su primer renglón es
«no mergees #N: falta X». Checkpoint humano = capturas con ruta, 2-3
opciones, tu recomendación y una pregunta cerrada. Pregunta pendiente: se
hace una vez y queda como `Pendiente humano:` en el ledger; no se repite.
Backlog autónomo: secuencial, NUNCA push/deploy desatendido, salta
decisiones del dueño explicando por qué, documenta lo que preguntarías.
Red lines: nunca main/master sin consentimiento explícito; nunca
implementers paralelos sobre el mismo estado; nunca re-despachar una tarea que el ledger marca completa.
