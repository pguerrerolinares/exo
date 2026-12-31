---
name: tdd
description: Usa antes de escribir código de producción que añade conducta con ramas o riesgo, o que arregla un bug. Verlo fallar primero por la razón esperada (el testigo puede ser efímero), código mínimo, verde, refactor; el test solo se queda si caza algo que la suite no caza.
---

# tdd

Destilado de `test-driven-development/SKILL.md` (superpowers 7.0.0, MIT © 2025 Jesse Vincent).

Velo fallar primero. Código mínimo para pasar. Si no lo viste fallar, no
sabes si lo que compruebas es lo correcto — ese es el principio.

## Regla central

No hay **conducta** de producción sin un testigo que falló primero (lo
trivial de «Qué no testear» no es conducta y queda fuera sin pedir permiso).
Código escrito antes del testigo se BORRA y se reimplementa — no se guarda
"como referencia", no se "adapta" mientras escribes el test. Borrar
significa borrar.

Son dos decisiones y se toman por separado:

1. **Verlo fallar: siempre.** El testigo es un test o una reproducción
   efímera (un script, el comando de `Verificación` del brief) corrida con
   `red-witness`: falla antes del cambio y pasa después. Efímera quiere
   decir que no se commitea.
2. **Commitear el test: solo si caza algo que la suite actual no caza.**
   Prefer no new test over a bad test. Antes de dejarlo en el repo, nombra la
   mutación del código que solo ese test detecta; si otro test ya la detecta,
   el tuyo sobra y se queda en testigo efímero.

Un **test malo** es cualquiera de estos:

- pasaría igual con el código roto: sin aserción, tautológico, con la
  expectativa calculada por el código bajo test, o que asevera sobre el mock;
- repite un fallo que otro test ya caza (la misma rama con otro literal);
- solo cae ante decisiones intencionales: el valor de una constante, la
  redacción de un mensaje, la estructura privada;
- prueba el framework, la stdlib o el glue, no tu conducta.

Excepciones legítimas SOLO con permiso explícito del humano: prototipos
desechables, código generado. En una corrida sin humano, solo si el encargo
dice que lo es, y con un `Ruling:` en el PR o en tu report.

## Ciclo Red-Green-Refactor

- **RED**: escribe un test mínimo que muestre el comportamiento esperado —
  un comportamiento por test (si el nombre necesita "and", pártelo), nombre
  que describe la conducta, código real (mocks solo si es inevitable).
- **Verify RED (obligatorio)**: corre el test y confirma que falla — no que
  erra — por la razón esperada (feature ausente, no un typo). Si pasa de
  primeras, el test está mal.
- **GREEN**: el código más simple que pasa el test. Sin features extra, sin
  refactor ajeno, sin "mejoras" más allá del test — YAGNI.
- **Verify GREEN (obligatorio)**: el test pasa, el resto sigue verde, output
  pristine (sin errores ni warnings). Si falla, se arregla el código, no el
  test. **Verde = la suite del proyecto entera** (el comando completo que
  define el proyecto), no solo el fichero del test que acabas de escribir.
  Un test nuevo verde con otra parte de la suite roja no es verde.
  Aunque tu tarea nombre un solo fichero de test, ese scope acota el
  entregable, no tu verificación. Única excepción: un dispatch de
  `exo:orchestrate` con «no commitees» (varias tareas en el mismo worktree);
  corre solo los tests de tu tarea y no declares verde la suite: la corre el
  orquestador. Todo fallo que muestre esa corrida, aunque
  no lo causaras, va en tu report por su nombre: un test rojo que viste pasar
  sin mencionarlo falsea el report por omisión.
- **REFACTOR**: solo en verde — quita duplicación, mejora nombres, extrae
  helpers. Sin añadir comportamiento.

## Qué no testear

One-liners, glue, constantes y prosa para humanos no llevan test: solo
ganan uno si validan, normalizan, derivan, imponen o causan side effects.
Los documentos que instruyen a agentes (skills, prompts) se prueban por la
conducta del agente que los consume, nunca con grep del texto. Los tests
de la conducta viajan en el mismo commit que la implementación.

## Bug fix

Primero un failing test que reproduce el bug, luego el ciclo completo. Nunca
arregles un bug sin test, y ese test se commitea siempre: el fallo ya se
observó en uso real y la suite demostró que no lo cazaba.

## Antes de declarar completo

Checklist: cada conducta nueva vista fallar por la razón esperada (testigo
con `red-witness`), cada test que commiteas caza algo que la suite no cazaba,
todo verde, output pristine. Cero tests nuevos es una entrega válida si hubo
testigo. Si no puedes marcar todo, no fue TDD — empieza de nuevo.

## Cuando te atascas

No sabes testear ⇒ escribe la API deseada o pregunta. Test complicado ⇒
diseño complicado, simplifica la interfaz. Todo requiere mock ⇒
acoplamiento, inyecta dependencias.

## Racionalizaciones de «tests después»

| Excusa | Realidad |
|---|---|
| «Pruebo después» | Un test escrito después pasa a la primera y no prueba nada: puede testear lo equivocado o la implementación, y nunca lo viste cazar el bug. Test-first obliga a ver el fallo. |
| «Tests después logran lo mismo» | Después responden «¿qué hace esto?»; antes, «¿qué debe hacer?». Sesgados por el código ya escrito, verifican lo que recuerdas, no lo que habrías descubierto. |
| «Ya lo probé a mano» | Lo manual es ad-hoc: sin registro, sin re-ejecución al cambiar el código, casos olvidados bajo presión. «Funcionó» ≠ exhaustivo. |
| «Borrar horas es un desperdicio» | Coste hundido: ese tiempo ya está gastado. Reescribir con TDD da confianza; conservar y añadir tests después, no. Lo que desperdicia es mantener código en el que no confías. |
| «TDD es dogmático, ser pragmático es adaptarse» | TDD es el camino pragmático: caza bugs antes del commit y permite refactorizar sin miedo. El atajo es depurar en producción, más lento. |

## Escribir buenos tests

Antes de escribir un test, añadir mocks o helpers de test, lee
`anti-patterns.md`: cada test nombra el fallo que caza.
