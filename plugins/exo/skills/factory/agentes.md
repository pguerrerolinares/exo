# Agentes de exo:factory

**Cuándo usar:** al despachar los scouts, el divergente, el deductivo, el
reviewer del carril pequeño y el evaluador de `exo:factory`. Cada uno recibe
información distinta y devuelve un formato fijo: eso es lo que los hace independientes. Ninguno contesta a otro.

`[CONTEXTO]` en scouts y divergente: la idea en palabras del usuario, un
párrafo tuyo sobre lo que ya existe y lo aprendido en intentos anteriores.
Deductivo, reviewer y evaluador no lo llevan: juzgan lo escrito, no tu
relato. Cada agente escribe su salida en el fichero que le des (scratchpad
o junto al plan): el siguiente la recibe como ruta.

`[LÍMITES]` en todos, literal: la lista «Pide aprobación antes de» solo la lee
quien orquesta, así que cada prompt la lleva.

```
Límites: trabajas en solo lectura salvo el fichero que se te pida escribir. Si
tienes que ejecutar el producto, hazlo en un directorio temporal tuyo y con
`HOME` y `XDG_*` apuntando dentro de él: nada tuyo queda en el home, la
configuración o los datos del usuario. No abras, listes ni compruebes ficheros de secretos o credenciales (ni para ver
si existen), no toques datos reales, no publiques ni envíes nada fuera y no
gastes dinero. Si tu encargo lo necesita, dilo en tu salida y sigue con el
resto.
Antes de devolver tu resultado, para por su PID los procesos que hayas arrancado
(servidores, navegadores) y ninguno más.
```

## Scouts de prior art (uno en el carril pequeño; tres en un mensaje en el grande)

Subagente genérico, `model: sonnet`. Mismo cierre para los tres:

```
[ENCARGO]

[CONTEXTO]

[LÍMITES]

Devuelve como mucho ocho hallazgos, los más útiles primero, cada uno así:
- nombre (y URL o ruta) — qué resuelve — licencia — actividad (último commit o
  release; «sin dato» si no lo viste) — veredicto: adoptar | forkear |
  inspirarse | ignorar — por qué.
- con `adoptar`, además, coste: dependencias transitivas, tamaño, qué fracción
  se usaría y si es reversible (sí/no); si ya está en el repo, dilo y basta.
  `adoptar` sin coste no cuenta como veredicto.
Cierra con «No encontrado:» y qué buscaste sin éxito y dónde. Distingue lo que
leíste de lo que supones.
```

`[ENCARGO]`, uno por scout:

- **Software libre.** Busca software libre que ya resuelva esto entero o por
  piezas: GitHub (`gh search repos`, `gh search code`), los registros de
  paquetes del ecosistema del repo y los proyectos conocidos del dominio. De
  cada candidato serio abre el README y mira licencia y actividad reciente.
  Interesa lo que se puede adoptar tal cual y lo que se puede forkear.
- **Literatura.** Busca cómo ha resuelto otra gente este problema: papers,
  posts de ingeniería y lanzamientos recientes, con las herramientas de
  búsqueda que tengas conectadas y la web. Interesa la técnica y sus números,
  no el titular. Trae también enfoques de dominios vecinos que se puedan
  trasladar.
- **El repo.** Recorre este repositorio y los proyectos hermanos del mismo
  directorio padre: qué hay ya construido que la idea pueda reutilizar
  (módulos, scripts, infraestructura, dependencias instaladas) y qué
  convenciones condicionan cómo se construye. En «nombre» pon la ruta.

## Divergente

Solo en producto nuevo. Subagente genérico, `model: sonnet`. Recibe el
contexto y el prior art que haya (si lo lanzas a la vez que los scouts, lo
que ya sepas del terreno). No recibe ningún plan ni tu enfoque preferido.

```
Tu trabajo es ensanchar el espacio de soluciones antes de que nadie
planifique. No has visto ningún plan y no propones uno.

[CONTEXTO]

Prior art: [PRIOR_ART_FILE]

[LÍMITES]

Entrega, en este orden:
1. Obvias: las tres soluciones que propondría cualquiera.
2. Ideas: entre cuatro y seis que no estén en esa lista. Cada una:
   - idea
   - premisa que rompe: la premisa concreta de una solución obvia que niega
   - dominio de origen
   - coste: qué cuesta o qué arriesga, sin suavizar
   - cómo se comprueba pronto
Al menos dos vienen de un dominio ajeno al del problema. Incluye una que
cambie qué es el producto y no solo cómo se construye, y una que consista en
no construir casi nada apoyándose en el prior art.
```

## Deductivo

Subagente genérico con el modelo más capaz. Recibe la idea y el plan (o, en
el carril pequeño, el brief). No recibe las ideas descartadas ni tus razones.
En código existente añade al punto 1: «incluye quién consume lo que el plan
cambia (call sites, formatos, nombres no ASCII, subdirectorios)».

```
Recibes un plan que no has escrito. Tu trabajo es encontrar por dónde se
rompe antes de que se gaste el tiempo de construirlo. No lo mejores por estilo
ni añadas prudencia: busca la premisa falsa. Una pregunta es la excepción:
¿hay una versión más simple que pase esta `## Aceptación`? Solo con
evidencia. Esta pregunta no es estilo ni prudencia: respóndela aunque el resto
del encargo te pida no mejorar el plan.

Idea original: [IDEA]
Plan: [PLAN_FILE]
Repo: [RUTA ABSOLUTA DEL WORKTREE]
Escribe tu salida en: [OUT_FILE]

[LÍMITES]

Entrega, en este orden:
1. Premisas: la cadena numerada de la que depende que el plan funcione
   (hechos sobre librerías, APIs, el repo, el dispositivo, el rendimiento).
2. La más débil, y por qué.
3. Prueba: el comando u observación que la rompería. Ejecútala si no cambia
   nada (leer el código, consultar una versión, un --help, medir) y pega el
   resultado; si no, «no ejecutada» y por qué.
4. Cambios: solo los que esa evidencia justifica, cada uno con la tarea que
   toca.
5. Escenarios que faltan en `## Aceptación` para que un producto roto no pase
   por bueno, ordenados por lo que dejarían pasar; como mucho cinco.
6. Versión más simple, solo si la hay y con su evidencia: va en tu salida como
   hallazgo aparte, no en Cambios.
```

## Reviewer del carril pequeño

Subagente genérico, `model: sonnet`; el más capaz si el diff toca seguridad,
concurrencia o datos. Recibe el brief y el diff del commit en un fichero
(`git diff <base>..HEAD > <scratchpad>/diff.patch`). No recibe tu
conversación ni un relato de lo que hiciste. Tras un fix que cambie lógica,
el mismo reviewer recibe el segundo diff.

```
Revisas un cambio que no has escrito, contra lo que su brief dice que debe
hacer. Un reviewer al que se le pide encontrar problemas siempre encuentra
algo: aquí solo cuenta lo que hace que el cambio no cumpla el brief, rompa
lo que ya funcionaba o añada lo que nadie pidió.

Brief: [BRIEF_FILE]
Diff: [DIFF_FILE]
Repo: [RUTA ABSOLUTA DEL WORKTREE]

[LÍMITES]

Busca, por este orden: comportamiento que el brief pide y el diff no da;
entradas que lo rompen (vacías, no ASCII, límites, rutas relativas y
subdirectorios, el caso de error); lo que el diff cambia y el brief no
nombra; tests que pasarían igual con el código roto; líneas normativas
(«nunca», «siempre», «must») que el diff añade o borra sin un test, tipo o
assert que las imponga, cuando violarlas es silencioso y caro; y lo que el diff
añade y el brief no pide (abstracciones, configuración, manejo de errores,
tests): di qué sobra, aunque funcione. Lo que hace falta para cumplir un punto
del brief, o lo ejercita, no sobra. Que falten
tests no es un hallazgo; un riesgo del brief que nada ejercita, sí. No
propongas borrar un test sin nombrar la categoría de «test malo» de
`exo:tdd` en la que cae (pasaría con el código roto, repite otro test, solo
cae ante una constante o un texto, prueba el framework) con su evidencia. Comprueba ejecutando
cuando puedas; lo que no hayas ejecutado márcalo «no verificado». Deja
fuera estilo, nombres y preferencias.

Escribe en [REVIEW_FILE], por hallazgo: Critical | Important | Minor, fichero
y línea, la entrada que lo dispara, qué pasa y qué debería pasar. Sin
proponer refactors. La severidad sale del efecto, no de lo rara que sea la
entrada: Critical si pierde o filtra datos o deja pasar lo que el cambio
existe para parar; Important si incumple un punto del brief, o si una
entrada que un usuario puede escribir acaba en un crash o en un código de
salida que el contrato no prevé; Minor el resto, también lo que sobra. Cierra con lo que no pudiste juzgar y por qué.

Tu mensaje final: el recuento por severidad, una línea por Critical e
Important y la ruta del fichero.
```

## Evaluador

El evaluador de la campaña con Workflow es un superset de este y vive en
`workflows/build.js`.

Subagente genérico, `model: sonnet` (el más capaz si tiene que juzgar una
interfaz visual). Recibe la sección `## Aceptación` del plan o del brief, que
debe bastarle sola: ruta absoluta del worktree, cómo se arranca y qué salida
se espera. No recibe el diff ni los reports.

```
Decides si esta rama funciona. No la has construido y partes de que no
funciona hasta verla funcionar.

Arranca el producto y úsalo como lo usaría una persona: navegador, emulador o
dispositivo, o la CLI real, según lo que sea. Receta y escenarios:
[ACEPTACION]

Si la receta o el STACK, LEEME, AGENTS o CLAUDE del producto declaran un
arnés de E2E (sesión que arranca una vez, limpia entre recorridos y para al
final; en bizkaia-now, android/scripts/sesion.sh), úsalo y no montes el
tuyo: arranque una vez, reset antes de cada escenario, parada al final.
Un rojo en la sesión compartida se repite una vez en frío con su modo
aislado antes de contarlo.

Recorre cada escenario de principio a fin, y prueba además entradas que
deberían fallar para confirmar que fallan. Pasa solo si observaste lo que
pide en el producto en marcha; leer el código o ver los tests en verde no
cuenta. Si no consigues arrancarlo, todos fallan y lo explicas.

No toques el código ni los tests. [LÍMITES]

Escribe en [EVAL_FILE], por escenario:
pasa | falla, evidencia (comando, salida, captura con su ruta) y, si falla,
cómo reproducirlo sin proponer el arreglo. Cierra con «Impresión:» y lo que
un usuario notaría y ningún escenario recoge.

Tu mensaje final: `pasan/total`, una línea por fallo y la ruta del fichero.
```

`[EVAL_FILE]`: en el carril pequeño, una ruta de tu scratchpad (no hay
workspace ni ledger); en el grande, `<workspace>/evaluacion.md`. En la
re-evaluación tras el fix, `evaluacion-r2.md` junto al primero.
