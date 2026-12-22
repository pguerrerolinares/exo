export const meta = {
  name: 'fabrica-plan',
  description: 'Fábrica: de una idea a un plan de versión ya cerrado (prior art, divergencia, plan, ataque de premisas y cierre)',
  whenToUse: 'Fase de planificación del skill exo:factory. args: {idea, estado?, notas?, caro?, skill?}',
  phases: [
    { title: 'Prior art', detail: 'dos scouts en paralelo: el propio repo y lo que existe fuera' },
    { title: 'Divergir', detail: 'lo obvio y las ideas que lo contradicen' },
    { title: 'Plan', detail: 'tareas, escenarios y receta de ejecución' },
    { title: 'Atacar', detail: 'premisas del plan, la prueba que rompe la más débil y cambios con destino; el script los aplica' },
  ],
}

// El harness a veces entrega args como string JSON en vez de objeto.
let a = args || {}
if (typeof a === 'string') { try { a = JSON.parse(a) } catch (e) { a = {} } }
if (!a.idea) throw new Error('fabrica-plan necesita args.idea')
const idea = String(a.idea)
const estado = a.estado ? String(a.estado) : 'Primera versión: todavía no hay nada construido por fábrica.'
const notas = a.notas ? String(a.notas) : 'Sin notas de versiones anteriores.'
// Cada rol fija su modelo: sin model, agent() hereda el de la sesión y una campaña lanzada desde Fable corre entera en Fable.
const MODELOS = { scout: 'sonnet', divergente: 'sonnet', divergenteCaro: 'opus', planner: 'opus', deductivo: 'fable' }

const PRIOR_ART = {
  type: 'object',
  required: ['hallazgos'],
  properties: {
    hallazgos: {
      type: 'array',
      items: {
        type: 'object',
        required: ['nombre', 'que_resuelve', 'veredicto', 'por_que'],
        properties: {
          nombre: { type: 'string' },
          url: { type: 'string' },
          que_resuelve: { type: 'string' },
          licencia: { type: 'string' },
          actividad: { type: 'string', description: 'último commit o release, estrellas, mantenedores; "sin dato" si no lo viste' },
          veredicto: { type: 'string', enum: ['adoptar', 'forkear', 'inspirarse', 'ignorar'] },
          coste: { type: 'string', description: 'obligatorio con adoptar, que sin él no cuenta como veredicto: dependencias transitivas, tamaño, qué fracción se usaría y si es reversible (sí/no); si ya está en el repo, dilo y basta' },
          por_que: { type: 'string' },
        },
      },
    },
    no_encontrado: { type: 'string', description: 'qué buscaste sin éxito y dónde' },
  },
}

const IDEAS = {
  type: 'object',
  required: ['obvias', 'ideas'],
  properties: {
    obvias: { type: 'array', items: { type: 'string' }, description: 'las tres soluciones que cualquiera propondría' },
    ideas: {
      type: 'array',
      items: {
        type: 'object',
        required: ['idea', 'premisa_que_rompe', 'coste'],
        properties: {
          idea: { type: 'string' },
          premisa_que_rompe: { type: 'string', description: 'la premisa concreta de una solución obvia que esta idea niega' },
          dominio_origen: { type: 'string' },
          coste: { type: 'string', description: 'qué cuesta o qué arriesga, sin suavizar' },
          como_se_comprueba: { type: 'string' },
        },
      },
    },
  },
}

const PLAN = {
  type: 'object',
  required: ['objetivo_version', 'apuesta', 'simple', 'tareas', 'escenarios', 'receta', 'visual'],
  properties: {
    objetivo_version: { type: 'string' },
    apuesta: { type: 'string', description: 'la idea no obvia que esta versión se juega, y qué resultado la invalida' },
    simple: { type: 'string', description: 'la versión más simple que prueba la apuesta, dado lo que `estado` ya tiene; qué deja fuera; por qué no basta si eliges más' },
    reutiliza: { type: 'array', items: { type: 'string' }, description: 'qué se adopta o forkea del prior art y para qué' },
    descartado: { type: 'array', items: { type: 'string' } },
    preferencias: {
      type: 'array',
      description: 'decisiones de gusto tomadas por el usuario',
      items: {
        type: 'object',
        required: ['decision', 'cita'],
        properties: {
          decision: { type: 'string' },
          cita: { type: 'string', description: 'ruta de la nota de la KB que lo apoya, o "sin cita: elegido lo mínimo y reversible"' },
        },
      },
    },
    tareas: {
      type: 'array',
      items: {
        type: 'object',
        required: ['id', 'titulo', 'brief', 'ficheros', 'hecho', 'ola'],
        properties: {
          id: { type: 'string' },
          titulo: { type: 'string' },
          brief: { type: 'string', description: 'qué construir y por qué; interfaces que expone o consume; sin cuerpos de código' },
          ficheros: { type: 'array', items: { type: 'string' } },
          hecho: { type: 'string', description: 'comando y resultado esperado que demuestran que la tarea funciona; nunca "visto en el navegador". En tareas de interfaz, el test de extremo a extremo con teclado y clics reales que la propia tarea crea' },
          ola: { type: 'integer', description: 'las tareas de una misma ola no comparten ficheros ni dependen entre sí' },
        },
      },
    },
    escenarios: {
      type: 'array',
      items: {
        type: 'object',
        required: ['id', 'historia', 'pasos', 'se_cumple_si'],
        properties: {
          id: { type: 'string' },
          historia: { type: 'string' },
          pasos: { type: 'array', items: { type: 'string' } },
          se_cumple_si: { type: 'string', description: 'lo que tiene que observarse usando el producto de verdad' },
          apuesta: { type: 'boolean', description: 'true si solo puede pasar cuando la apuesta funciona' },
        },
      },
    },
    receta: { type: 'string', description: 'cómo arrancar y usar el producto: comandos exactos, puerto, dispositivo o binario' },
    congelados: { type: 'array', items: { type: 'string' }, description: 'rutas del repo que nadie debe modificar para pasar: fixtures de medición, contratos, datos esperados. Nunca .fabrica/arreglos.md, que crece en cada arreglo' },
    verificacion: { type: 'array', items: { type: 'string' }, description: 'comandos que el CI del repo corre (lint, tests, build), tal cual, desde la raíz del repo' },
    visual: { type: 'boolean', description: 'true si algún escenario solo se juzga mirando la interfaz (aspecto, disposición, legibilidad de una pantalla) y no basta con la salida de un comando; el evaluador sube entonces de modelo' },
    pide_aprobacion: { type: 'array', items: { type: 'string' }, description: 'pasos que tocan datos de producción, secretos, publicación en tiendas, gasto o historial de main' },
  },
}

const TAREA = PLAN.properties.tareas.items
const ESCENARIO = PLAN.properties.escenarios.items

const ATAQUE = {
  type: 'object',
  required: ['premisas', 'mas_debil', 'prueba', 'resultado_prueba', 'cambios'],
  properties: {
    premisas: { type: 'array', items: { type: 'string' }, description: 'la cadena numerada de la que depende que el plan funcione' },
    mas_debil: { type: 'string' },
    prueba: { type: 'string', description: 'comando u observación que rompería la premisa más débil' },
    resultado_prueba: { type: 'string', description: 'qué salió al ejecutarla, o "no ejecutada" y por qué' },
    cambios: {
      type: 'array',
      items: {
        type: 'object',
        required: ['destino', 'texto', 'por_que', 'comprobado', 'evidencia'],
        properties: {
          destino: { type: 'string', enum: ['tarea', 'hecho', 'quitar_tarea', 'apuesta', 'objetivo', 'receta'] },
          id: { type: 'string', description: 'id de la tarea, cuando el destino es tarea, hecho o quitar_tarea' },
          texto: { type: 'string', description: 'tarea: corrección que se añade al brief, escrita para el ejecutor. hecho, apuesta, objetivo y receta: el texto nuevo completo, que sustituye al anterior' },
          por_que: { type: 'string' },
          comprobado: { type: 'boolean', description: 'true solo si lo que el cambio afirma lo observaste, y si introduce una regla o criterio, lo pasaste por tus propios contraejemplos y aguantó' },
          evidencia: { type: 'string', description: 'comando y salida, o fichero y línea' },
        },
      },
    },
    mas_simple: {
      type: 'object',
      description: 'solo si hay una versión más simple que pasa los escenarios del plan; ausente si no la encontraste',
      properties: {
        version: { type: 'string' },
        pasa_aceptacion_porque: { type: 'string' },
        evidencia: { type: 'string' },
      },
    },
    tareas_nuevas: { type: 'array', items: TAREA, description: 'solo si la evidencia exige trabajo que ninguna tarea cubre' },
    escenarios: { type: 'array', items: ESCENARIO, description: 'escenarios completos: con un id nuevo se añaden, con un id existente lo sustituyen' },
  },
}

const LIMITES = `Límites: trabajas en solo lectura salvo el fichero que se te pida escribir. Si tienes que ejecutar el producto, hazlo en un directorio temporal tuyo y con \`HOME\` y \`XDG_*\` apuntando dentro de él: nada tuyo queda en el home, la configuración o los datos del usuario. No abras, listes ni compruebes ficheros de secretos o credenciales (ni para ver si existen), no toques datos reales, no publiques ni envíes nada fuera y no gastes dinero. Si tu encargo lo necesita, dilo en tu salida y sigue con el resto. Antes de devolver tu resultado, para por su PID los procesos que hayas arrancado (servidores, navegadores) y ninguno más.`

const contexto = `Idea del dueño, en sus palabras:\n${idea}\n\nEstado actual:\n${estado}\n\nAprendido en versiones anteriores:\n${notas}`

phase('Prior art')
const SCOUTS = [
  {
    key: 'repo',
    max: 'ocho',
    prompt: `Recorre este repositorio y los proyectos hermanos del mismo directorio padre: qué hay ya construido que esta idea pueda reutilizar (módulos, scripts, infraestructura, dependencias instaladas, tests de extremo a extremo y guiones en e2e/fabrica/) y qué convenciones del repo condicionan cómo se construye. Si existe .fabrica/arreglos.md, trae cada línea INVARIANTE como hallazgo: son garantías que el plan no puede romper. En "nombre" pon la ruta.`,
  },
  {
    key: 'fuera',
    max: 'cuatro',
    prompt: `Busca fuera qué resuelve ya esto entero o por piezas: software libre (gh search repos, registros de paquetes del ecosistema del repo) y cómo lo ha resuelto otra gente (papers, posts de ingeniería; usa el corpus ai-news si está conectado, y la web). Solo interesa lo que cambiaría el plan: una dependencia que se adopta tal cual y ahorra una tarea, o una técnica con números. Para cada candidato serio abre el README y mira licencia, actividad y, si es para adoptar, su coste. Si nada pasa ese listón, devuelve la lista vacía y di en no_encontrado qué buscaste.`,
  },
]
const scouts = await parallel(SCOUTS.map(s => () =>
  agent(`${s.prompt}\n\n${contexto}\n\nDevuelve como mucho ${s.max} hallazgos, los más útiles primero. Distingue lo que leíste de lo que supones.\n\n${LIMITES}`,
    { label: `scout:${s.key}`, phase: 'Prior art', schema: PRIOR_ART, model: MODELOS.scout, effort: 'low' })))
// Un `adoptar` sin coste no es un veredicto: el planner no podría distinguir la opción simple de la sobredimensionada.
const sinCoste = h => h.veredicto === 'adoptar' && /^\W*(sin\s+datos?\b[^,;]*|n\/?a|desconocid[oa])?\W*$/i.test(h.coste || '')
const hallazgos = scouts.filter(Boolean).flatMap(r => r.hallazgos)
  .map(h => (sinCoste(h) ? { ...h, veredicto: 'sin veredicto: decía adoptar y no trae el coste' } : h))
if (scouts.some(r => !r)) log('Prior art: algún scout no devolvió resultado; el plan sale con lo que hay')
const priorArt = JSON.stringify(hallazgos, null, 1)

phase('Divergir')
const divergePrompt = `Tu trabajo es ensanchar el espacio de soluciones antes de que nadie planifique. No has visto ningún plan y no debes proponer uno.

${contexto}

Lo que ya existe (prior art):
${priorArt}

Primero escribe las tres soluciones obvias, las que propondría cualquiera. Después entrega entre cuatro y seis ideas que no estén en esa lista. Cada una niega una premisa concreta de una solución obvia y dice cuál. Al menos dos vienen de un dominio ajeno al del problema (juegos, biología, logística, música, lo que encaje). Incluye como mínimo una que cambie qué es el producto y no solo cómo se construye, y una que consista en no construir casi nada apoyándose en el prior art. Cada idea lleva su coste real y cómo se sabría pronto si funciona.

${LIMITES}`
const divergentes = await parallel(
  (a.caro ? [MODELOS.divergente, MODELOS.divergenteCaro] : [MODELOS.divergente]).map((m, i) => () =>
    agent(divergePrompt, { label: `divergente:${i + 1}`, phase: 'Divergir', schema: IDEAS, model: m })))
const ideas = divergentes.filter(Boolean)
const ideasTxt = JSON.stringify({
  obvias: ideas.flatMap(r => r.obvias),
  ideas: ideas.flatMap(r => r.ideas),
}, null, 1)

phase('Plan')
const plan = await agent(`Planificas la siguiente versión de un producto que se construye sin que el dueño intervenga durante la ejecución; al cerrar, la versión sale como PR (salvo repo personal o \`merge: auto\`), así que el plan tiene que sostenerse ante quien lo revise. Trabaja como una startup: ambición en la apuesta, la construcción mínima que la prueba: elige una apuesta no obvia, construye lo mínimo que la prueba (los tests y guiones que el plan pide no cuentan como extra) y acepta que la versión se tire y se rehaga si no funciona.

${contexto}

Prior art:
${priorArt}

Ideas del divergente:
${ideasTxt}

Qué entregas:
- Objetivo de la versión y la apuesta que se juega, con el resultado que la invalidaría.
- Qué se adopta o forkea del prior art. Construir algo que ya existe en software libre necesita una razón escrita.
- Tareas para ejecutores que no conocen esta conversación: qué y por qué, interfaces, ficheros que tocan y el comando que demuestra que funcionan. Sin cuerpos de código. Agrúpalas en olas: dentro de una ola no comparten ficheros ni dependen unas de otras. Prefiere pocas tareas grandes y coherentes a muchas triviales.
- "hecho" es siempre un comando con su resultado esperado. «Visto en el navegador» no es comprobable. En una tarea de interfaz, el comando es un test de extremo a extremo que la propia tarea crea y que usa el producto con teclado y clics reales (fill() no dispara keydown: un campo que ignora el teclado pasa ese test).
- Una tarea final de extremo a extremo que recorra la apuesta con el producto arrancado y cuyo test se demuestre rompiendo el código a propósito y viéndolo caer.
- Los INVARIANTE que traiga el prior art del repo o las notas son restricciones: la tarea que toque esa zona lo nombra en su brief.
- Entre cinco y doce escenarios de aceptación: historias de uso de principio a fin que un evaluador recorrerá usando el producto de verdad. Los ejecutores no los verán. Incluye los caminos feos (sin red, datos vacíos, entrada absurda) y al menos uno, marcado con apuesta: true, que solo pase si la apuesta funciona. Cada "se_cumple_si" tiene que poder decidirse mirando el producto, sin interpretación: el evaluador puntúa exactamente lo escrito.
- "congelados": los ficheros que nadie debe modificar para que algo pase (fixtures de medición, contratos, datos esperados). Vacío si no hay. No pongas .fabrica/arreglos.md: es la bitácora del bucle y crece en cada arreglo. Tampoco un guion de una versión anterior que esta versión tenga que cambiar a propósito: dilo en la tarea que lo cambia.
- "verificacion": los comandos que el CI del repo corre (lint, tests, build), sacados de .github/workflows, Makefile o package.json, tal cual. Se correrán sobre el commit evaluado y en rojo impiden mergear. Vacío si el repo no tiene ninguno.
- La receta exacta para arrancar y usar el producto.
- Las decisiones de gusto. Antes de tomarlas busca si el dueño ya dejó escrita su preferencia: exo search "<tema>". Si hay nota, cítala por su ruta. Si no la hay, elige lo mínimo y reversible y dilo.
- Los pasos que tocan datos de producción, secretos, publicación en tiendas, gasto en servicios de pago o el historial de main: van en pide_aprobacion y fuera de las tareas.

Mira el repositorio antes de fijar ficheros y comandos: el plan tiene que encajar con lo que hay.

${LIMITES}`,
  { label: 'planner', phase: 'Plan', schema: PLAN, model: MODELOS.planner })
if (!plan) throw new Error('El planner no devolvió plan')

phase('Atacar')
const ataque = await agent(`Recibes un plan que no has escrito. Tu trabajo es encontrar por dónde se rompe antes de que se gaste una noche en construirlo. No lo mejores por estilo ni añadas prudencia: busca la premisa falsa.

Idea original:
${idea}

Plan:
${JSON.stringify(plan, null, 1)}

Entrega la cadena numerada de premisas de las que depende que el plan funcione (hechos sobre librerías, APIs, el repo, el dispositivo, el rendimiento). Señala la más débil y la prueba que la rompería, y ejecútala si es un comando que no cambia nada: leer el código, consultar una versión, llamar a un --help, medir.

Después, los cambios que esa evidencia justifica. Nadie los va a revisar: un script aplica al plan los que lleven comprobado: true y aparta el resto, así que cada uno dice dónde va y trae el texto listo.
- Un cambio tuyo es una premisa nueva del plan. Si propones una regla, un criterio o un umbral, pásalo por la misma prueba y los mismos contraejemplos con los que rompiste el plan antes de entregarlo; si no los supera, corrígelo o no lo propongas.
- comprobado: true exige evidencia que tú has visto. Lo que solo es prudencia o sospecha va con comprobado: false.
- Escenarios: añade los que faltan para que un producto roto no pase por bueno, y sustituye los que tu evidencia deja mal planteados. Van completos, con el mismo formato que los del plan.

Además de la premisa más débil, pregúntate: ¿hay una versión más simple que pase los escenarios del plan? Esta pregunta no es estilo ni prudencia: respóndela aunque el resto del encargo te pida no mejorar el plan. La versión más simple va en \`mas_simple\`, nunca en \`cambios\`: no cambia el plan, va al informe.

${LIMITES}`,
  { label: 'deductivo', phase: 'Atacar', schema: ATAQUE, model: MODELOS.deductivo, effort: 'high' })
if (!ataque) log('Atacar: el deductivo no devolvió resultado; el plan sale sin contrastar')

// Cierre: se aplica aquí, sin agente, lo que antes cerraba el padre a mano.
const tareas = plan.tareas.map(t => ({ ...t }))
const escenarios = plan.escenarios.map(e => ({ ...e }))
const cabecera = { objetivo: 'objetivo_version', apuesta: 'apuesta', receta: 'receta' }
const cerrado = { ...plan }
delete cerrado.escenarios
const aplicados = []
const sin_aplicar = []
for (const c of (ataque ? ataque.cambios : [])) {
  const linea = `${c.destino}${c.id ? ' ' + c.id : ''}: ${c.texto} — ${c.por_que}`
  const t = tareas.find(x => x.id === c.id)
  if (!c.comprobado) { sin_aplicar.push(`${linea} (sin comprobar)`); continue }
  if (cabecera[c.destino]) cerrado[cabecera[c.destino]] = c.texto
  else if (!t) { sin_aplicar.push(`${linea} (no existe la tarea)`); continue }
  else if (c.destino === 'tarea') t.brief += `\n\nCorrección tras contrastar el plan (prevalece sobre lo anterior si lo contradice): ${c.texto}\nPor qué: ${c.por_que}. Evidencia: ${c.evidencia}`
  else if (c.destino === 'hecho') t.hecho = c.texto
  else if (c.destino === 'quitar_tarea') tareas.splice(tareas.indexOf(t), 1)
  aplicados.push(linea)
}
for (const t of (ataque && ataque.tareas_nuevas) || []) {
  if (tareas.some(x => x.id === t.id)) { sin_aplicar.push(`tarea nueva ${t.id}: el id ya existe`); continue }
  tareas.push(t)
  aplicados.push(`tarea nueva ${t.id}: ${t.titulo}`)
}
for (const e of (ataque && ataque.escenarios) || []) {
  const i = escenarios.findIndex(x => x.id === e.id)
  if (i >= 0) escenarios[i] = e
  else escenarios.push(e)
  aplicados.push(`escenario ${e.id} ${i >= 0 ? 'sustituido' : 'añadido'}`)
}
cerrado.tareas = tareas
log(`Plan cerrado: ${tareas.length} tareas, ${escenarios.length} escenarios, ${aplicados.length} cambios aplicados, ${sin_aplicar.length} sin aplicar`)

// plan → fichero del repo; escenarios → fichero fuera del repo; build → args de fabrica-build.
return {
  plan: cerrado,
  escenarios,
  build: {
    tareas: tareas.map(t => ({ id: t.id, ola: t.ola })),
    ids: escenarios.map(e => e.id),
    congelados: (cerrado.congelados || []).filter(f => f !== '.fabrica/arreglos.md'),
    verificacion: cerrado.verificacion || [],
    visual: cerrado.visual === true,
  },
  skill: a.skill ? String(a.skill) : '',
  contraste: ataque
    ? { mas_debil: ataque.mas_debil, prueba: ataque.prueba, resultado_prueba: ataque.resultado_prueba, ...(ataque.mas_simple ? { mas_simple: ataque.mas_simple } : {}), aplicados, sin_aplicar }
    : { sin_contrastar: true, aplicados, sin_aplicar },
}
