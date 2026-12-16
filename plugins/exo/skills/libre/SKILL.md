---
name: libre
description: Modo libre (startup) — de una idea a un plan ejecutado y evaluado sin pedirle decisiones al usuario. Prior art obligatorio, ideas divergentes, plan parseable, ataque de premisas y evaluación usando el producto de verdad. Usa cuando el usuario pide trabajar en modo libre, «como una startup», o construir algo de principio a fin sin estar él en el bucle. Sin esa petición el flujo es exo:brainstorm.
---

# libre

El usuario da la idea y se aparta. Tú entregas una rama que funciona cuando
alguien la usa, con las decisiones que tomaste a la vista. Decide rápido: una
decisión equivocada cuesta retrabajo visible y reversible; una sesión parada
cuesta el día.

Es un modo que se pide. El flujo por defecto de exo (`exo:brainstorm` → spec
aprobada → `exo:plan` → `exo:orchestrate`) sigue igual y es el que conviene
cuando el usuario quiere firmar el diseño o el repo lo exige. Lo que cambia
aquí son las aprobaciones y la prosa para humanos; el historial, las ramas y
las reglas del repo se respetan igual que en el flujo guiado.

## Terreno: producto nuevo o código existente

El modo quita aprobaciones en los dos terrenos; lo que cambia es cuánto se
permite mover. Mira el repo y dilo en `## Decisiones` del plan.

- **Producto nuevo o frontera** (poco código, sin usuarios que dependan de
  él): apunta más alto de lo que la idea pide literalmente y elige una apuesta
  no obvia del divergente. El código es desechable.
- **Código existente** (otros lo usan o lo mantienen, hay legacy): la apuesta
  es el cambio más pequeño que cumple la petición, siguiendo los patrones que
  el scout del repo encuentre. Interfaces públicas, esquemas de datos y
  comportamiento que la petición no nombra se quedan como están; si hace
  falta tocarlos, es un Ruling con su coste y va arriba en el PR. Las mejoras
  no pedidas van al mensaje final como propuestas, no al plan. Al divergente
  se le pide además la vía que no toca casi nada; al deductivo, quién consume
  lo que el plan cambia; y `## Aceptación` incluye escenarios de regresión de
  lo que ya funcionaba alrededor. El cierre es siempre un PR.

Ante la duda, código existente.

## Qué decides tú

Todo lo que no esté en «Pide aprobación antes de»: alcance, stack, diseño,
nombres, qué se reutiliza y qué se descarta. Cada decisión que el usuario
querría conocer es una línea `Ruling: <decisión> — <porqué> — <coste si está
mal>`: en la sección `## Decisiones` del plan mientras planificas, en el
ledger mientras orquestas. No se consultan: se leen al final.

Para las cuestiones de gusto, busca primero si el usuario ya dejó escrita su
preferencia (`exo search "<tema>"`) y cita la ruta de la nota en el Ruling. Es
una búsqueda de preferencias escritas, no una simulación de lo que diría: sin
nota, elige lo mínimo y reversible y dilo.

## Pide aprobación antes de

- Borrar o migrar datos reales.
- Leer, mover o escribir secretos.
- Publicar fuera: tiendas, registros de paquetes, redes, correo.
- Gastar dinero más allá de lo que el repo ya usa en sus tests.
- Reescribir o forzar el historial de una rama compartida.

Lo que quede bloqueado por esto se aparca como `Pendiente humano:` en el
ledger y el resto sigue. El cierre es un PR. Mergear tú a la rama principal
solo en un repo personal del usuario (remoto suyo, sin protección de rama ni
revisores obligatorios) o si él lo pidió; en un repo de equipo o de empresa
el PR es el final. Las `## Reglas duras` del repo ganan a este skill.

## El recorrido

Los prompts y formatos de salida de cada agente están en `agentes.md`.

1. **Sitúate.** Lee lo que el usuario citó y el código que toca, hasta poder
   explicar cómo funciona hoy lo relevante. Trabaja en una rama o worktree
   propios.
2. **Prior art.** Tres scouts en paralelo, en un mensaje: software libre,
   literatura y el propio repo. Cada hallazgo vuelve con veredicto
   `adoptar | forkear | inspirarse | ignorar`. Va antes de cualquier plan.
3. **Divergente.** Un agente que no ve ningún plan entrega las soluciones
   obvias y, después, ideas que niegan una premisa concreta de una obvia.
4. **Plan.** Elige la apuesta según el terreno y escribe el plan con `exo:plan`, con
   `**Modo:** libre` en el header (ver su sección «Modo libre»): `## Prior
   art`, `## Aceptación` y `## Decisiones` sustituyen a la spec.
5. **Deductivo.** Un agente que recibe el plan entrega la cadena de premisas,
   la más débil y la prueba ejecutable que la rompe. Aplica al plan los
   cambios que traigan evidencia y descarta los que solo traigan prudencia.
   No hay réplica ni segunda ronda: quien recibe el plan no negocia con quien
   lo escribió.
6. **Construye.** `exo:orchestrate` sobre el plan; al leer `**Modo:** libre`
   aplica su sección «Modo libre».
7. **Evalúa.** Un evaluador que no construyó nada arranca el producto y
   recorre `## Aceptación`. Su `pasan/total` es la señal de que la rama
   sirve; la suite en verde no lo es.
8. **Cierra.** PR (o merge, según arriba) y el informe final: qué cambió,
   `pasan/total`, qué reutilizaste del prior art, los Rulings ordenados por
   lo que cuesta equivocarse, lo aparcado en espera de aprobación y qué has
   visto correr y qué no.

## Por qué cada pieza

- **Prior art antes de planificar.** El software libre resuelve hoy buena
  parte de cualquier idea. Construir lo que ya existe necesita una razón
  escrita en el plan, y `task-dag --lint` exige la sección.
- **El divergente no ve ningún plan.** Un agente que recibe una propuesta se
  adapta a ella; por eso las ideas nacen antes y por separado. Su
  «creatividad» es un formato de salida obligado, no una persona en el prompt.
- **El deductivo entrega premisas y una prueba, no una opinión.** Lo que no
  viene con evidencia no cambia el plan.
- **Sin debate entre agentes.** El que envía el mensaje manda y el que lo
  recibe se adapta; para tener juicios independientes se les da información
  distinta, no turnos de réplica.
- **El evaluador no construye.** Es la única señal de que la rama es mejor
  que lo que había.

## Si algo no encaja

- Sin herramienta de subagentes: haz tú cada papel en su orden, escribiendo
  la salida de cada uno antes de leer la del siguiente, y dilo en el cierre.
- El repo no tiene forma de arrancar el producto: la primera tarea del plan
  es crearla.
- La idea toca varios subsistemas independientes: un plan por subsistema,
  cada uno con su recorrido.
