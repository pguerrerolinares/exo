---
name: factory
description: Fábrica autónoma (modo startup) — de una idea a un cambio construido y evaluado sin pedirle firmas al usuario. Tres recorridos según tamaño - carril pequeño (por defecto; aceptación, implementa el agente principal, reviewer y evaluador frescos), carril grande sin Workflow (prior art, plan parseable, orchestrate en paralelo) y campaña con Workflow (versiones planificadas, construidas y evaluadas por scripts). Usa cuando el usuario pide construir algo de principio a fin sin firmar, «modo libre», «como una startup» o fábrica. Sin esa petición el flujo es exo:brainstorm.
---

# factory

El usuario da la idea y no firma nada por el camino. Tú entregas una rama
que funciona cuando alguien la usa, con las decisiones que tomaste a la
vista. Decide rápido: una decisión equivocada cuesta retrabajo visible y
reversible; una sesión parada cuesta el día.

El modo cambia una sola cosa respecto al flujo guiado (`exo:brainstorm` →
spec aprobada → `exo:plan` → `exo:orchestrate`): quién firma. Aquí no firma
nadie hasta el PR. Las piezas que dan señal (aceptación escrita antes de
construir, ataque de premisas, review del diff, evaluador que usa el
producto, Rulings) son las mismas en los dos. El historial, las ramas y las
reglas del repo se respetan igual.

El tiempo importa: el recorrido se dimensiona al cambio. Una feature de
pocas tareas no pasa por el carril grande ni por la campaña.

## Elige recorrido

Elige al situarte y dilo en una línea. Ante la duda, pequeño; si a mitad
resulta que no cabe, sube de recorrido y dilo.

- **Carril pequeño** (por defecto): el cambio cabe en una sesión, o en dos o
  tres piezas que no se pisan ficheros. Lo implementas tú; sin plan
  parseable, sin `exo:orchestrate`, sin ledger.
- **Carril grande sin Workflow**: más de tres tareas, varias olas, o un
  producto nuevo entero, y no se usa Workflow. Plan parseable (`exo:plan`) y
  `exo:orchestrate`, construyendo en paralelo.
- **Campaña con Workflow**: solo si el usuario la pide o el producto es nuevo
  y grande, y solo si la herramienta `Workflow` está disponible (está entre
  tus herramientas o entre las diferidas). Lee `campana.md`.

Sin `Workflow` (Codex, o un Claude Code que no la tenga) el trabajo grande
va por «Carril grande sin Workflow». La campaña es el recorrido caro: ~2 h y
decenas de USD por versión, y por eso el defecto es el pequeño.

## Terreno: producto nuevo o código existente

El modo quita firmas en los dos terrenos; lo que cambia es cuánto se permite
mover.

- **Producto nuevo o frontera** (poco código, sin usuarios que dependan de
  él): ambición en la apuesta, la construcción mínima que la prueba; elige
  una apuesta no obvia y constrúyela con lo mínimo que la demuestra. Aquí sí se despacha el divergente. El código es
  desechable.
- **Código existente** (otros lo usan o lo mantienen, hay legacy): la apuesta
  es el cambio más pequeño que cumple la petición, siguiendo los patrones del
  repo. Interfaces públicas, esquemas de datos y comportamiento que la
  petición no nombra se quedan como están; si hace falta tocarlos, es un
  Ruling con su coste y va arriba en el PR. Las mejoras no pedidas van al
  informe final como propuestas. Sin divergente. La aceptación incluye
  regresión de lo que ya funcionaba alrededor. El cierre es siempre un PR.

Ante la duda, código existente.

### Si te lanza `exo:sections`

El prompt trae una sección de un mapa (`exo:sections`, `lanzar.md`). El
terreno es código existente. El alcance son las pathspecs de la sección y las
reglas del mapa; nada fuera. La rama es `factory/simplify-<id>-<sha7>`: si
naciste como `worktree-<n>`, renómbrala con `git branch -m`. Antes del PR
corre `sections-check <mapa> --rama <id>`, con la ruta absoluta que trae el
prompt, y tiene que salir 0. Si esa ruta no existe, para antes del PR y avisa.

## Qué decides tú

Todo lo que no esté en «Pide aprobación antes de»: alcance, stack, diseño,
nombres, qué se reutiliza y qué se descarta. Cada decisión que el usuario
querría conocer es una línea `Ruling: <decisión> — <porqué> — <coste si está
mal>`. No se consultan: se leen al final.

Para las cuestiones de gusto, busca primero si el usuario ya dejó escrita su
preferencia (`exo search "<tema>"`) y cita la ruta de la nota en el Ruling. Es
una búsqueda de preferencias escritas, no una simulación de lo que diría: sin
nota (o si solo salen bitácoras), elige lo mínimo y reversible y dilo.

## Pide aprobación antes de

- Borrar o migrar datos reales.
- Leer, mover o escribir secretos.
- Publicar fuera: tiendas, registros de paquetes, redes, correo.
- Gastar dinero más allá de lo que el repo ya usa en sus tests.
- Reescribir o forzar el historial de una rama compartida.

Lo que quede bloqueado por esto se aparca como `Pendiente humano:` y el resto
sigue. Mergear tú a la rama principal solo en un repo
personal del usuario (remoto suyo, sin protección de rama ni revisores
obligatorios) o si él lo pidió; en un repo de equipo o de empresa el PR es
el final. Los subagentes no leen esta lista: cada prompt de `agentes.md` lleva
sus límites. El cierre está en `## Cierre`.

## Carril pequeño

Un subagente cuesta tokens, tarda en recoger el contexto que tú ya tienes y
devuelve un resumen con pérdida. Aquí solo se delega lo que gana algo con
ello: una mirada que no ha visto tu razonamiento, o trabajo independiente en
paralelo. La cadena leer → brief → implementar → arreglar comparte
demasiado contexto para repartirla: la haces tú. Es la excepción de este
carril a «el padre no implementa»; en el grande sigue valiendo.

Prompts en `agentes.md`.

1. **Sitúate y mira el prior art.** Lee lo que el usuario citó y el código
   que toca; busca tú en el repo qué hay ya que sirva. Scout aparte solo si
   la búsqueda pasa de unos diez ficheros o sale del repo (software libre en
   producto nuevo), y entonces en `haiku` o `sonnet`. Rama o worktree
   propios.
2. **Brief con aceptación.** Un fichero corto fuera del repo (scratchpad):
   qué se construye y por qué, ficheros previstos, el comando que demuestra
   que funciona, veredicto del prior art, los Rulings y `## Aceptación`
   (receta para arrancar el producto y los escenarios, con entradas que
   deben fallar y, en código existente, regresión). `## Aceptación` la lee
   alguien que no tiene nada más: lleva la ruta absoluta del worktree, cómo
   se arranca y qué salida se espera. Es tu contrato y la base del PR. Lleva
   la línea `Simple:` (forma y razones en `../brainstorm/SKILL.md` §
   Principios); si lo que construyes es un instrumento, media frase con su
   coste diario.
3. **Deductivo sobre el brief.** Subagente fresco. Mientras corre no esperes
   parado: escribe los tests en rojo de lo que no dependa de una premisa
   dudosa (solo los que cacen algo que la suite no caza: `exo:tdd` separa
   ver fallar de commitear el test). Al volver, aplica los cambios que
   traigan evidencia y ajusta esos tests. Se salta solo si el cambio no descansa en ninguna premisa de
   librería, plataforma o código ajeno y el brief no crea ficheros que no
   sean de test, ni dependencias, ni flags o claves de configuración públicas
   nuevas.
4. **Implementa tú**, con `exo:tdd`: sin tests, docs, anotaciones de tipo,
   manejo de errores ni refactor que nadie pidió; los tests que el brief pide
   sí se escriben. Commitea en tu rama al acabar: la
   review se hace sobre un commit. Si el cambio se parte en dos o tres
   piezas con ficheros disjuntos y de verdad independientes, ahí sí: un
   `exo:executor` por pieza, cada uno en su worktree, en un mensaje.
5. **Review y evaluador, a la vez, ambos frescos.** El reviewer de
   `agentes.md` (no el de `exo:orchestrate`, que pide un plan, un report y un
   paquete que aquí no existen) recibe el brief y el diff en un fichero. El
   evaluador recibe `## Aceptación`. Ninguno recibe tu conversación.
6. **Arregla tú** los Critical/Important y los escenarios que fallan, y
   re-corre sus tests. De los Minor, los que cuesten una línea y lo que
   sobra (se quita, o se queda con un Ruling); el resto, y lo que el reviewer
   no pudo juzgar, al informe. Cada punto de la
   «Impresión» del evaluador se decide: defecto de este cambio (se arregla),
   defecto que ya estaba (issue) o gusto (informe). Si el fix cambia lógica
   más allá de lo señalado, el mismo reviewer revisa ese segundo diff; el
   evaluador repasa solo lo que falló. Una vuelta más como máximo; lo que
   quede abierto va al informe como Ruling.
7. **Cierra.** PR y el informe final (abajo; el cuerpo del PR lleva sus
   «Dos cosas»).

## Carril grande sin Workflow

1. **Sitúate.** Rama o worktree propios y, si existen, lee `.fabrica/config.md`,
   `.fabrica/notas.md` y `.fabrica/arreglos.md`.
2. **Prior art.** Los tres scouts (prompts en `agentes.md`) en un mensaje. En producto nuevo, el
   divergente va en ese mismo mensaje con lo que ya sepas del terreno.
3. **Plan.** `exo:plan` con `**Modo:** libre` en el header (su sección «Modo
   libre»): `## Prior art`, `## Aceptación` y `## Decisiones` sustituyen a
   la spec; `## Mutación` y `## Recursos compartidos` solo si hacen falta.
4. **Deductivo** sobre el plan. Aplica lo que traiga evidencia. Sin réplica
   ni segunda ronda: quien recibe el plan no negocia con quien lo escribió.
5. **Construye en paralelo.** `exo:orchestrate`, que al leer `**Modo:**
   libre` aplica su sección «Modo libre»: todas las tareas de la ola en un
   mensaje y, además, las de olas posteriores que `task-brief --adelanta`
   acepte.
6. **Evalúa y cierra.** El evaluador de `agentes.md` recorre `## Aceptación`;
   su `pasan/total` va al informe final. En repo de equipo el cierre es el PR
   (`## Cierre`): no mergeas tú.

## Campaña con Workflow

Antes de lanzar nada, lee `campana.md` entero: trae el bucle (planificar,
construir, evaluar, arreglar, decidir) y los Workflows de `workflows/`.
Invocar este skill pidiendo campaña es la autorización para lanzar los dos
Workflows (`workflows/plan.js` y `workflows/build.js`). «Qué decides tú» y
«Pide aprobación antes de» valen igual; el cierre sigue `## Cierre`.
Los Workflows salen del directorio base del Skill invocado, nunca de una
versión elegida a mano en la caché de plugins, y la campaña deja su sello de
versión en `.fabrica/notas.md` (`campana.md`, paso 1).

## Cierre

Claves de `.fabrica/config.md`, una por línea:

- `merge: pr` por defecto: el cierre es un PR.
- `merge: auto`: merge y tag sin PR. Sin él, solo en repo personal (remoto del
  usuario, sin protección de rama ni revisores obligatorios).
- `push: no` por defecto: sin `push: si`, nada sube.

En repo de equipo, una versión por invocación y el tag `fabrica/vN` se pone
tras mergear el PR. Las `## Reglas duras` del repo ganan a este skill.

## Informe final

Qué cambió, `pasan/total` del evaluador, qué reutilizaste del prior art, los
Rulings ordenados por lo que cuesta equivocarse (si elegiste algo mayor que
la versión simple, `Ruling: elegí X sobre Y — no basta porque… — coste si
está mal`, el primero si es puerta de un sentido; si elegiste la simple, una
línea; la «Versión más simple» del deductivo (ítem 6 de su salida; `mas_simple` en campaña) va al mismo sitio), lo aparcado en espera de
aprobación y qué has visto correr y qué no. Mientras trabajas no narres cada
paso, pero si el usuario está mirando y pregunta, contéstale.

Dos cosas van **en el cuerpo del PR**, aunque estén también en el informe:
quien decide el merge lee el PR, y el informe de una corrida sin nadie delante
no lo lee nadie.

- **Desacuerdo no seguido.** Si un subagente recomendó algo que no hiciste
  (la «Versión más simple» incluida): qué recomendó y quién, lo que midió a
  favor y por qué no lo seguiste. «Descartado X» sin decir que lo recomendó un
  revisor no vale.
- **Commits sin revisar.** Los que ningún reviewer leyó, por sha, con qué
  cambian y si el evaluador llegó a probarlos; si no hay ninguno, no pongas
  nada.

## Modelos

El más capaz solo donde decide: el deductivo y, en el carril grande, la
review final. Scouts en `haiku` si es una búsqueda simple y `sonnet` si hay
que leer y juzgar; divergente, reviewer y evaluador en `sonnet`. El
evaluador sube si tiene que juzgar una interfaz visual; en campaña lo decide
el campo `visual` del plan. Nunca dejes que un subagente herede tu modelo:
nómbralo siempre, salvo en `exo:executor`, que lo trae fijo y va sin `model`
(`../orchestrate/SKILL.md` § PARIDAD CRÍTICA). En campaña, `MODELOS` de
`plan.js` y `build.js` fija cada rol (deductivo `fable`, planner y rediseño `opus`, el resto `sonnet`); el reviewer del
carril pequeño sube si el diff toca seguridad, concurrencia o datos. Un subagente con el
mismo modelo que tú no da una respuesta más lista, solo paralelismo o una
segunda mirada: no delegues para «pensarlo mejor».

## Por qué cada pieza

- **Prior art antes de construir.** El software libre resuelve hoy buena
  parte de cualquier idea. Construir lo que ya existe necesita una razón
  escrita.
- **El deductivo entrega premisas y una prueba, no una opinión.** Lo que no
  viene con evidencia no cambia el plan.
- **El divergente no ve ningún plan** y solo se usa en producto nuevo: en
  código existente casi nada de lo que propone llega al plan.
- **Sin debate entre agentes.** El que envía el mensaje manda y el que lo
  recibe se adapta; para tener juicios independientes se les da información
  distinta, no turnos de réplica.
- **El evaluador no construye.** La suite en verde no dice que la rama
  sirva; haberla visto funcionar, sí.

## Si algo no encaja

- Sin herramienta de subagentes: haz tú cada papel en su orden, escribiendo
  la salida de cada uno antes de leer la del siguiente, y dilo en el cierre.
- El repo no tiene forma de arrancar el producto: crearla es la primera
  tarea.
- Workflow no arranca o falla a mitad de campaña: sigue por «Carril grande
  sin Workflow» con lo aprendido y anótalo.
- La idea toca varios subsistemas independientes: un recorrido por
  subsistema.
