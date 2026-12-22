export const meta = {
  name: 'fabrica-build',
  description: 'Fábrica: construye una versión por olas y la evalúa y arregla en bucle hasta un commit evaluado',
  whenToUse: 'Fase de construcción del skill exo:factory. args: {plan, escenarios, ids, guiones, rama, tareas?, congelados?, verificacion?, base?, skill?, notas?, continuar?, rondas?, replay?, ejecutor?, visual?}. Sin tareas corre solo el bucle evaluar → arreglar.',
  phases: [
    { title: 'Construir', detail: 'una tarea por ejecutor; olas de varias tareas en worktrees aislados' },
    { title: 'Integrar', detail: 'une las ramas de la ola, corre la suite y borra las ramas unidas' },
    { title: 'Evaluar', detail: 'ronda 1 completa y deja guiones; las siguientes repiten guiones y miran a mano solo lo que cambió' },
    { title: 'Arreglar', detail: 'un ejecutor con los fallos y su historia; rediseño si algo reincide' },
    { title: 'Verificar', detail: 'los checks del repo que declara el plan, sobre el commit evaluado' },
  ],
}

// El harness a veces entrega args como string JSON en vez de objeto.
let a = args || {}
if (typeof a === 'string') { try { a = JSON.parse(a) } catch (e) { a = {} } }
const txt = v => (v ? String(v) : '')
const lista = v => (Array.isArray(v) ? v : [])
const plan = txt(a.plan)
const escenarios = txt(a.escenarios)
const guiones = txt(a.guiones)
const rama = txt(a.rama)
const ids = lista(a.ids).map(String)
const tareas = lista(a.tareas).filter(t => t && t.id)
if (!plan) throw new Error('fabrica-build necesita args.plan (ruta absoluta al plan de la versión)')
if (!escenarios || !ids.length) throw new Error('fabrica-build necesita args.escenarios (ruta absoluta) y args.ids (ids de los escenarios)')
if (!guiones) throw new Error('fabrica-build necesita args.guiones (directorio fuera del repo para los guiones)')
if (tareas.length && !rama) throw new Error('fabrica-build necesita args.rama (rama de la versión) para construir')
const notas = txt(a.notas)
const ejecutor = a.ejecutor === undefined ? 'exo:executor' : a.ejecutor
const rondas = Number.isInteger(a.rondas) && a.rondas > 0 ? a.rondas : 4
const replay = a.replay !== false
// .fabrica/arreglos.md es la memoria del bucle: cada arreglo la amplía y nadie la reescribe. No es un congelado.
const BITACORA = '.fabrica/arreglos.md'
const congeladosPlan = [...new Set(lista(a.congelados).map(String).filter(f => f && f !== BITACORA))]
const verificacion = lista(a.verificacion).map(String).filter(Boolean)
// Al relanzar manda la base del primer lanzamiento: un HEAD posterior ya lleva dentro lo que haya tocado un congelado.
const base = txt(a.continuar && a.continuar.base) || txt(a.base)
const skill = txt(a.skill)
// Cada rol fija su modelo: sin model, agent() hereda el de la sesión y una campaña lanzada desde Fable corre entera en Fable.
// El executor trae el suyo (sonnet) en su definición; ejecutorSinTipo cubre ejecutor: ''.
const MODELOS = {
  evaluador: a.visual === true ? 'opus' : 'sonnet',
  redisenio: 'opus',
  ejecutorSinTipo: 'sonnet',
  integrar: 'sonnet',
  checks: 'sonnet',
}

const TRABAJO = {
  type: 'object',
  required: ['estado', 'resumen'],
  properties: {
    estado: { type: 'string', enum: ['hecho', 'parcial', 'bloqueado'] },
    resumen: { type: 'string' },
    rama: { type: 'string', description: 'rama en la que quedaron los commits (git branch --show-current)' },
    commits: { type: 'array', items: { type: 'string' } },
    comprobado: { type: 'string', description: 'comando que corriste y su resultado literal' },
    usado: { type: 'string', description: 'si tocaste interfaz: qué hiciste con el producto arrancado (teclas, clics) y qué viste; vacío si no hay interfaz' },
    mutacion: { type: 'string', description: 'qué línea rompiste a propósito y qué test cayó; vacío si no aplica' },
    invariante: { type: 'string', description: 'solo en rediseño: qué queda garantizado y en qué único sitio' },
    decisiones: { type: 'array', items: { type: 'string' }, description: 'cada una: decisión — por qué — qué cuesta si está mal' },
  },
}

const INTEGRACION = {
  type: 'object',
  required: ['integradas', 'verde'],
  properties: {
    integradas: { type: 'array', items: { type: 'string' }, description: 'una entrada por rama: id de la tarea y nombre de la rama; la que no nombres aquí ni en sin_integrar cuenta como no integrada' },
    sin_integrar: { type: 'array', items: { type: 'string' }, description: 'una entrada por rama: id de la tarea, nombre de la rama y por qué' },
    verde: { type: 'boolean' },
    salida: { type: 'string' },
  },
}

const EVALUACION = {
  type: 'object',
  required: ['commit', 'limpio', 'arranca', 'resultados', 'hallazgos'],
  properties: {
    commit: { type: 'string', description: 'git rev-parse HEAD del código que evaluaste' },
    limpio: { type: 'boolean', description: 'false si git status mostraba cambios sin commitear en el producto' },
    arranca: { type: 'boolean' },
    resultados: {
      type: 'array',
      description: 'uno por escenario, todos',
      items: {
        type: 'object',
        required: ['id', 'pasa', 'evidencia'],
        properties: {
          id: { type: 'string' },
          pasa: { type: 'boolean', description: 'solo si observaste lo que piden sus pasos y su se_cumple_si; nada más entra aquí' },
          evidencia: { type: 'string', description: 'lo que hiciste y lo que viste: comando, salida, captura con su ruta' },
          fallo: { type: 'string', description: 'cómo reproducirlo, sin proponer el arreglo' },
        },
      },
    },
    hallazgos: {
      type: 'array',
      description: 'lo que un usuario notaría y ningún escenario recoge; no cambia ningún "pasa"',
      items: {
        type: 'object',
        required: ['clave', 'que', 'gravedad', 'reproduccion'],
        properties: {
          clave: { type: 'string', description: 'nombre corto y estable, en minúsculas con guiones; el mismo problema lleva la misma clave en todas las rondas' },
          que: { type: 'string' },
          gravedad: { type: 'string', enum: ['perdida_datos', 'seguridad', 'regresion', 'roto', 'molesto'], description: 'perdida_datos: destruye o corrompe datos que el usuario no recupera; seguridad: expone datos, secretos o permisos; regresion: deja de funcionar algo que funcionaba antes de esta versión; roto: una función prometida no hace lo que dice; molesto: funciona pero estorba. Todas menos molesto bloquean el merge' },
          reproduccion: { type: 'string' },
        },
      },
    },
    cerrados: { type: 'array', items: { type: 'string' }, description: 'claves de hallazgos abiertos que comprobaste que ya no se reproducen' },
    guiones_fragiles: { type: 'array', items: { type: 'string' }, description: 'ids cuyo guion falló por culpa del guion y tuviste que retocar' },
    congelados_tocados: { type: 'array', items: { type: 'string' }, description: 'ficheros congelados del plan que el diff modifica' },
  },
}

const CHECKS = {
  type: 'object',
  required: ['commit', 'resultados'],
  properties: {
    commit: { type: 'string', description: 'git rev-parse HEAD donde corriste los comandos' },
    resultados: {
      type: 'array',
      description: 'uno por comando, en el mismo orden en que te los dieron',
      items: {
        type: 'object',
        required: ['cmd', 'ejecutado', 'exit'],
        properties: {
          cmd: { type: 'string' },
          ejecutado: { type: 'boolean', description: 'false si no llegó a correr de verdad: faltan dependencias que no pudiste instalar, o una caché se saltó el trabajo' },
          exit: { type: 'integer' },
          rojo_en_base: { type: 'boolean', description: 'solo con exit distinto de 0: también sale rojo en la base de la rama principal' },
          salida: { type: 'string', description: 'las últimas líneas que explican el resultado' },
        },
      },
    },
  },
}

const opts = extra => (ejecutor ? { agentType: ejecutor, ...extra } : { model: MODELOS.ejecutorSinTipo, ...extra })
const reglaCongelados = `${congeladosPlan.length ? `Ficheros congelados del plan, que nadie modifica para que algo pase: ${congeladosPlan.join(', ')}. Antes de cada commit, git diff --cached --stat -- ${congeladosPlan.join(' ')} tiene que salir vacío. Si para cumplir tu encargo tendrías que cambiar uno, no lo cambies: devuelve "bloqueado" nombrando el fichero y lo que choca con él.
` : ''}${BITACORA} solo crece: se añade al final y no se reescribe ni se borra lo que ya tiene (git diff -- ${BITACORA} no puede tener líneas que empiecen por "-").`
const LIMPIO = 'Termina con git status --short vacío: lo que tu trabajo genera y el producto usa (goldens, snapshots, ficheros generados) va en el commit, y lo que sobra se borra.'
const marco = `Plan de la versión: ${plan} (JSON; lee "objetivo_version").
Si existe ${BITACORA} en el repo, léelo antes de tocar nada: cada línea INVARIANTE es una garantía que ya costó varias rondas y tu cambio no puede romperla.
${reglaCongelados}
${notas ? 'Aprendido antes:\n' + notas + '\n' : ''}`
const LIMITES = `Límites: trabajas en solo lectura salvo el fichero que se te pida escribir. Si tienes que ejecutar el producto, hazlo en un directorio temporal tuyo y con \`HOME\` y \`XDG_*\` apuntando dentro de él: nada tuyo queda en el home, la configuración o los datos del usuario. No abras, listes ni compruebes ficheros de secretos o credenciales (ni para ver si existen), no toques datos reales, no publiques ni envíes nada fuera y no gastes dinero. Si tu encargo lo necesita, dilo en tu salida y sigue con el resto. Antes de devolver tu resultado, para por su PID los procesos que hayas arrancado (servidores, navegadores) y ninguno más.`
const LIMITES_EJECUTOR = 'Límites de ejecutor: escribes solo en tu worktree y en lo que la tarea encarga. Si ejecutas el producto, hazlo en un directorio temporal tuyo con `HOME` y `XDG_*` apuntando dentro de él. No abras, listes ni compruebes ficheros de secretos o credenciales, no toques datos reales, no publiques ni hagas push y no gastes dinero. Si la tarea lo exige, devuelve estado "bloqueado" explicando qué falta. Antes de devolver tu resultado, para por su PID los procesos que hayas arrancado (servidores, navegadores) y ninguno más.'
const comoHumano = 'Usar la interfaz es teclear y hacer clic de verdad: page.keyboard, pressSequentially, click. fill() y asignar .value no disparan keydown y no cuentan como haberla usado.'

function briefTarea(t, aislada) {
  return `${marco}
Tu tarea es ${t.id}: está en "tareas" de ese plan (jq '.tareas[] | select(.id=="${t.id}")' ${plan}). Lee su brief entero, con sus correcciones si las trae, sus ficheros y su "hecho".
${aislada ? `
Trabajas en un worktree propio a la vez que otros ejecutores, y ese worktree nace de la rama principal, no de la versión. Lo primero: git reset --keep ${rama}, que deja tu rama en la versión. No mezcles la principal: lo que traiga entraría en la versión al integrar. Si el comando falla, devuelve "bloqueado" con su salida.` : ''}

Decide tú lo que el brief no fija y anótalo en "decisiones"; nadie va a contestarte preguntas. Cambios mínimos: sin tests, docs, anotaciones de tipo, manejo de errores ni refactor que nadie pidió; el test de "hecho" sí se escribe. ${LIMITES_EJECUTOR}

Está hecha cuando el comando de "hecho" da lo que dice; pega su resultado literal en "comprobado". Si la tarea toca interfaz, además:
- Arranca el producto (campo "receta" del plan) y recorre lo que construiste. ${comoHumano} Cuéntalo en "usado".
- Deja ese recorrido como test automático en el repo, con las mismas teclas y clics.
- Demuestra que el test puede fallar: rompe a propósito la línea que lo sostiene, míralo caer y restáurala. Ponlo en "mutacion". Un test que no has visto caer no cuenta.

Haz commit añadiendo rutas explícitas y devuelve la rama y los commits. ${LIMPIO}`
}

// ---------- Construir ----------
const MUERTO = { estado: 'sin_resultado', resumen: 'el ejecutor no devolvió resultado' }
const olas = [...new Set(tareas.map(t => t.ola || 1))].sort((x, y) => x - y)
const hechas = []
const decisiones = []
// Lo que falta no se tapa construyendo ni evaluando encima: la primera ola incompleta corta la construcción.
let corte = ''
let reanudable = false // murió un agente (cuota, facturación): no hay nada que arreglar, se reanuda
let pendientes = []    // ids por construir o por integrar, en orden
const sinIntegrar = []

for (const ola of olas) {
  const lote = tareas.filter(t => (t.ola || 1) === ola)
  const aislada = lote.length > 1
  const res = await parallel(lote.map(t => () =>
    agent(briefTarea(t, aislada), opts({
      label: `tarea:${t.id}`, phase: 'Construir', schema: TRABAJO,
      ...(aislada ? { isolation: 'worktree' } : {}),
    })).then(r => ({ ...(r || MUERTO), id: t.id }))))
  // parallel deja null donde el agente lanzó: también es un agente muerto, no una tarea que no existió.
  const ok = res.map((r, i) => r || { ...MUERTO, id: lote[i].id })
  const siguientes = tareas.filter(t => (t.ola || 1) > ola).map(t => t.id)
  ok.forEach(r => (r.decisiones || []).forEach(d => decisiones.push(`${r.id}: ${d}`)))
  hechas.push(...ok.map(r => ({ id: r.id, estado: r.estado, rama: r.rama, commits: r.commits, resumen: r.resumen, comprobado: r.comprobado, usado: r.usado, mutacion: r.mutacion })))

  const muertas = ok.filter(r => r.estado === 'sin_resultado').map(r => r.id)
  const bloqueadas = ok.filter(r => r.estado === 'bloqueado')
  const porHacer = ok.filter(r => muertas.includes(r.id) || bloqueadas.includes(r)).map(r => r.id).concat(siguientes)
  const conRama = aislada ? ok.filter(r => r.rama && !muertas.includes(r.id) && !bloqueadas.includes(r)) : []
  const nombra = r => `${r.id}: rama ${r.rama} (${(r.commits || []).join(' ')})`
  // Una tarea aislada que no dice su rama no puede integrarse: callarlo sería darla por incluida.
  if (aislada) ok.filter(r => !r.rama && !muertas.includes(r.id) && !bloqueadas.includes(r)).forEach(r => sinIntegrar.push(`${r.id}: no dijo en qué rama quedó`))
  if (muertas.length) {
    corte = `ola ${ola}: sin resultado de ${muertas.join(', ')}`
    reanudable = true
    pendientes = porHacer
    sinIntegrar.push(...conRama.map(nombra))
    break
  }

  if (aislada) {
    const ramas = conRama.map(nombra)
    if (ramas.length) {
      const integ = await agent(`Varias tareas se construyeron en paralelo, cada una en su rama. Intégralas en la rama ${rama} (compruébala con git branch --show-current en este checkout) con git merge, una a una, resolviendo los conflictos a favor de que las dos funcionen. Después corre la suite o el build del repo y devuelve la salida.

${ramas.join('\n')}

No borres trabajo de ninguna rama para que el merge pase. Si una rama no se puede integrar sin romper otra, déjala en sin_integrar y di por qué.
Cada rama que quede integrada ya no hace falta: bórrala con git branch -d (nunca -D) y quita su worktree si sigue en git worktree list.

${LIMITES_EJECUTOR}`,
        { label: `integrar:ola-${ola}`, phase: 'Integrar', schema: INTEGRACION, model: MODELOS.integrar, effort: 'low' })
      if (!integ) {
        corte = `ola ${ola}: el integrador no devolvió resultado`
        reanudable = true
        pendientes = porHacer
        sinIntegrar.push(...ramas)
        break
      }
      if (!integ.verde) log(`Ola ${ola}: integración sin verde; lo verá el evaluador`)
      sinIntegrar.push(...lista(integ.sin_integrar))
      // El integrador contesta en texto libre (id, rama o ambos); la que no nombra en ningún lado cuenta como no integrada.
      const dichas = lista(integ.integradas).concat(lista(integ.sin_integrar)).join(' ').split(/[^\p{L}\p{N}_./-]+/u)
        .map(p => p.replace(/[.]+$/, ''))
      sinIntegrar.push(...conRama.filter(r => !dichas.includes(r.id) && !dichas.includes(r.rama)).map(nombra))
    }
  }
  if (bloqueadas.length || sinIntegrar.length) {
    corte = `ola ${ola}: ` + bloqueadas.map(r => `${r.id} bloqueada (${r.resumen})`)
      .concat(sinIntegrar.map(r => `sin integrar ${r}`)).join('; ')
    pendientes = porHacer
    break
  }
}

// ---------- Evaluar ----------
// Todo menos "molesto": una función prometida que no hace lo que dice no se mergea aunque los escenarios pasen.
const BLOQUEA = ['perdida_datos', 'seguridad', 'regresion', 'roto']
const rojo = {}       // id de escenario → [{ronda, fallo}] de cada evaluación en la que falló
const hallazgos = {}  // clave → {que, gravedad, reproduccion, ronda, vistas, abierto}
// Memoria de una ejecución anterior de este bucle (su return.continuar): un fallo más y se rediseña.
const cont = a.continuar && typeof a.continuar === 'object' ? a.continuar : {}
lista(cont.reincidentes).forEach(id => {
  rojo[String(id)] = [{ ronda: 0, fallo: 'ya falló dos veces en una ejecución anterior; su historia está en .fabrica/arreglos.md' }]
})
// Los hallazgos abiertos se heredan abiertos: si nadie comprueba que ya no ocurren, siguen bloqueando.
lista(cont.hallazgos).forEach(h => { if (h && h.clave) hallazgos[h.clave] = { ...h, vistas: h.vistas || 1, abierto: true } })
const heredados = Object.keys(hallazgos)
const fragiles = new Set()
let rojosReplay = 0
const congelados = new Set(lista(cont.congelados).map(String))

const comun = `No has construido esta versión y partes de que no funciona hasta verla funcionar. No toques el código ni los tests del repo: describe cada fallo de forma reproducible y deja el arreglo a otros.

Escenarios: ${escenarios} (JSON; ids: ${ids.join(', ')}). Cómo arrancar el producto: campo "receta" de ${plan}.
Guiones: ${guiones}/ (fuera del repo; quien construye no los ve).

Arnés de E2E: si la receta o el STACK, LEEME, AGENTS o CLAUDE del producto declaran uno (una sesión que arranca el producto una vez, lo deja como recién arrancado entre guiones y lo para al final; en bizkaia-now es android/scripts/sesion.sh, con su uso en la cabecera), úsalo tal cual: tus guiones lo llaman y no reinventan arranque, base de datos, emulador ni ayudantes propios. Su forma de uso, con los nombres que dé el arnés:
- Arranque una vez por pasada (en bizkaia-now, sesion.sh up, o up --api si el escenario necesita la API), reset antes de cada guion y parada al final (down), también si la pasada se corta.
- Lo que va seguido sin mirar entre pasos, en el formato rápido del arnés (en bizkaia-now, un flow de Maestro con sesion.sh flow: ~0,2 s por assert). Las miradas paso a paso (sesion.sh emu: ~2,3 s cada una) solo para leer bounds o estado entre toques. La base de datos de la sesión, por su vía (sesion.sh sql).
- Un guion rojo en la sesión compartida se repite una vez en frío, con el modo aislado del arnés (en bizkaia-now, android/scripts/e2e-aislado.sh), antes de contarlo como rojo: vale el resultado en frío, y si difiere del de la sesión lo dices en su evidencia.
Si el producto no declara arnés, cada guion se arranca y se limpia solo.

Dos cosas separadas, que no se mezclan:
- "resultados" es la puntuación. Un escenario pasa si y solo si observaste, con el producto en marcha, lo que piden sus pasos y su "se_cumple_si". Leer el código o ver tests en verde no cuenta. Si los pasos escritos se cumplen, pasa, aunque hayas visto otra cosa fea por el camino.
- "hallazgos" es todo lo demás que un usuario notaría: va con su clave, su gravedad y cómo reproducirlo, y no cambia ningún "pasa".

Gravedades: perdida_datos, destruye o corrompe datos que el usuario no recupera (también con una entrada absurda: un número negativo que borra de más es perdida_datos); seguridad, expone datos, secretos o permisos; regresion, deja de funcionar algo que funcionaba antes de esta versión; roto, una función prometida no hace lo que dice; molesto, funciona pero estorba. Todas menos molesto impiden mergear mientras sigan abiertas. Clasifica por lo que le pasa al usuario: no rebajes una para que no bloquee ni subas lo que solo molesta.

Congelados del plan: ${congeladosPlan.join(', ') || 'ninguno'}. ${BITACORA} solo puede crecer: si su diff borra o cambia líneas que ya tenía, cuenta también como congelado tocado.

${comoHumano}
Empieza por git rev-parse HEAD y git status --short: devuelve el commit, y "limpio" en false si hay cambios sin commitear en el producto.

${LIMITES}`

function evaluarFresco(ronda) {
  return agent(`Eres quien decide si esta versión funciona.

${comun}

Arranca el producto y úsalo como lo usaría una persona: navegador con Playwright, emulador o dispositivo, o la CLI real, según lo que sea. Recorre cada escenario de principio a fin. Si no consigues arrancarlo, "arranca" es false, todos fallan y lo explicas.

Según recorres cada escenario, deja su guion en ${guiones}/<id>.<ext>: un ejecutable que repite tu recorrido sin ti. Parte de un estado conocido que él mismo prepara o que le deja el reset del arnés (no depende de lo que dejó otro guion), usa teclado y ratón reales, comprueba lo que pide "se_cumple_si" y sale con 0 solo si se cumple. Espera a lo que el usuario vería, no a tiempos fijos ni a selectores de implementación. Deja en ${guiones}/LEEME el comando que arranca el producto (con arnés, su arranque) y el que corre todos los guiones (con arnés, con su reset antes de cada uno y su parada al final). Al final córrelos todos una vez: el código de salida de cada uno tiene que coincidir con tu veredicto; si no coincide, el guion está mal y lo corriges.

${base ? `Mira git diff --stat ${base} HEAD -- ${congeladosPlan.concat(BITACORA).join(' ')}: los congelados que aparezcan modificados, y ${BITACORA} si perdió líneas, van en congelados_tocados.

` : ''}Si el repo tiene e2e/fabrica/, son guiones de versiones anteriores: córrelos también. Cada uno que caiga sin que el plan de esta versión lo haya querido cambiar es un hallazgo de gravedad "regresion".${heredados.length ? `

Una ejecución anterior dejó hallazgos abiertos: ${heredados.map(k => `${k} (${hallazgos[k].reproduccion})`).join('; ')}. Repite la reproducción de todos: pon en "cerrados" los que ya no ocurren y en "hallazgos", con su misma clave, los que siguen.` : ''}`,
    { label: `evaluador:${ronda}`, phase: 'Evaluar', schema: EVALUACION, model: MODELOS.evaluador, effort: 'high' })
}

function evaluarReplay(ronda, previo, pendientes) {
  const abiertos = Object.keys(hallazgos).filter(k => hallazgos[k].abierto)
  const bloquean = abiertos.filter(k => BLOQUEA.includes(hallazgos[k].gravedad))
  return agent(`Vuelves a evaluar una versión después de un arreglo. La evaluación anterior fue sobre el commit ${previo}; solo hay que volver a mirar lo que ese arreglo pudo cambiar.

${comun}

1. git diff --stat ${previo} HEAD te dice qué tocó el arreglo. Si toca alguno de los congelados de arriba, o git diff ${previo} HEAD -- ${BITACORA} tiene líneas que empiezan por "-", ponlo en congelados_tocados.
2. Arranca el producto y corre todos los guiones (${guiones}/LEEME dice cómo), también los que el diff no parece tocar: la suite entera es la red contra un arreglo que rompe otra cosa. El código de salida de cada guion es el resultado de su escenario, con dos excepciones que miras a mano, recorriendo el escenario escrito:
   - Los que estaban en rojo y ahora salen en verde: ${pendientes.join(', ') || 'ninguno'}. Un guion en verde no basta para darlos por arreglados.
   - Los que estaban en verde y ahora salen en rojo. Si el producto hace lo que pide el escenario y el que falla es el guion, corrige el guion, márcalo en guiones_fragiles y el escenario pasa. Si falla el producto, el arreglo rompió algo: es un fallo.
3. Hallazgos abiertos: ${abiertos.map(k => `${k} (${hallazgos[k].reproduccion})`).join('; ') || 'ninguno'}. ${bloquean.length ? `Repite siempre la reproducción de los que bloquean (${bloquean.join(', ')}), los toque el diff o no: mientras no los cierres, la versión no se mergea. Del resto, repite` : 'Repite'} la reproducción de los que el diff pueda haber tocado y pon en "cerrados" los que ya no ocurren. En "hallazgos" van solo los nuevos, o los abiertos que siguen (con su misma clave).
4. Mira a mano lo que el diff toca y ningún guion cubre. No explores más allá.

Devuelve un resultado por cada escenario, todos.`,
    { label: `evaluador:${ronda}`, phase: 'Evaluar', schema: EVALUACION, model: MODELOS.evaluador, effort: 'medium' })
}

// Convierte una evaluación en el estado de la ronda. Un id sin resultado es un fallo.
function asentar(ev, ronda, esReplay) {
  const porId = {}
  ev.resultados.forEach(r => { porId[r.id] = r })
  const fallos = []
  ids.forEach(id => {
    const r = porId[id]
    if (ev.arranca && r && r.pasa) return
    const fallo = !ev.arranca ? 'el producto no arranca' : r ? (r.fallo || r.evidencia) : 'el evaluador no devolvió resultado para este escenario'
    fallos.push({ id, fallo })
    ;(rojo[id] = rojo[id] || []).push({ ronda, fallo })
  })
  lista(ev.cerrados).forEach(k => { if (hallazgos[k]) hallazgos[k].abierto = false })
  ev.hallazgos.forEach(h => {
    const viejo = hallazgos[h.clave]
    hallazgos[h.clave] = { ...h, ronda: viejo ? viejo.ronda : ronda, vistas: (viejo ? viejo.vistas : 0) + 1, abierto: true }
  })
  lista(ev.guiones_fragiles).forEach(id => fragiles.add(id))
  lista(ev.congelados_tocados).forEach(f => congelados.add(f))
  if (esReplay) rojosReplay += fallos.length + lista(ev.guiones_fragiles).length
  const bloqueantes = Object.keys(hallazgos).filter(k => hallazgos[k].abierto && BLOQUEA.includes(hallazgos[k].gravedad))
  return { fallos, bloqueantes, sucio: !ev.limpio }
}

let ronda = 1
// Con continuar.desde la primera evaluación ya es un replay contra ese commit: relanzar el bucle sale barato.
const reanuda = replay && Boolean(cont.desde)
const incompleta = Boolean(corte)
let ev = null
if (!incompleta) {
  ev = reanuda ? await evaluarReplay(1, String(cont.desde), lista(cont.rojos).map(String)) : await evaluarFresco(1)
  if (!ev) { corte = 'el evaluador no devolvió resultado'; reanudable = true }
}
let estado = ev ? asentar(ev, 1, reanuda) : null
let sinEvaluar = false
const invariantes = []

// ---------- Arreglar ----------
// Un árbol sucio también es trabajo pendiente: si nadie commitea lo generado, la versión no se mergea nunca.
const pendientesDe = e => e.fallos.length + e.bloqueantes.length + congelados.size + (e.sucio ? 1 : 0)
while (estado && pendientesDe(estado) && ronda < rondas) {
  const antes = pendientesDe(estado)
  const reinciden = estado.fallos.filter(f => rojo[f.id].length >= 2).map(f => f.id)
    .concat(estado.bloqueantes.filter(k => hallazgos[k].vistas >= 2))
  const redisena = reinciden.length > 0
  const detalle = estado.fallos.map(f => {
    const previas = rojo[f.id].slice(0, -1)
    return `- ${f.id}: ${f.fallo}${previas.length ? '\n  Ya falló antes y se dio por arreglado: ' + previas.map(p => `[ronda ${p.ronda}] ${p.fallo}`).join(' | ') : ''}`
  }).concat(estado.bloqueantes.map(k => `- ${k} (${hallazgos[k].gravedad}): ${hallazgos[k].que}. Reproducción: ${hallazgos[k].reproduccion}`))
    .concat([...congelados].map(f => f === BITACORA
      ? `- ${f} perdió o cambió líneas que ya tenía: devuélvele lo que se quitó y deja lo nuevo como añadido al final`
      : `- ${f} es un fichero congelado del plan y se modificó: devuélvelo a como estaba y arregla el producto, no la medida. Antes mira quién lo cambió: si git log --format=%h ${base || '<commit que añadió el plan>'}..HEAD -- ${f} lista algún commit que ya está en la rama principal (git branch -a --contains <commit>), lo trajo una mezcla y devolverlo desharía ese cambio en la principal. En ese caso no lo toques: devuelve "bloqueado" con «mezcla de fuera de la versión: ${f}, <commit de la principal>»`))
    .concat(estado.sucio ? ['- La evaluación encontró cambios sin commitear (git status --short no estaba vacío): commitea lo que el producto usa (goldens, generados) y borra lo que sobra'] : [])
    .join('\n')
  const cierre = `No cambies lo que el evaluador observa para que parezca que pasa: fixtures, datos esperados, mediciones y los ficheros congelados del plan no se tocan. ${LIMITES_EJECUTOR}
Comprueba el arreglo usando el producto arrancado, no solo con tests. ${comoHumano}
Antes de terminar añade al final de ${BITACORA} una entrada corta por causa: qué fallaba, cuál era la causa y qué cambiaste. Quien arregle después nace sin memoria y solo tendrá ese fichero.
Haz commit añadiendo rutas explícitas (incluido ${BITACORA}). ${LIMPIO} Devuelve qué cambiaste y el comando que lo comprueba con su salida.`

  const fix = redisena
    ? await agent(`${marco}
Un evaluador usó el producto y esto no funciona. Parte de ello ya se arregló en rondas anteriores y ha vuelto a fallar: ${reinciden.join(', ')}.

${detalle}

Cuando lo mismo cae varias veces por caminos distintos, lo roto no es cada camino: falta una garantía. Otro parche en el punto donde se vio el síntoma abrirá otro hueco. Para lo que reincide:
1. Lee .fabrica/arreglos.md y los commits de los arreglos anteriores (git log) para ver qué se parcheó y por qué no bastó.
2. Enuncia en una frase el invariante que el producto tiene que cumplir pase lo que pase.
3. Busca el único sitio por el que pasan todos los caminos (el servidor, el almacén de estado, un tipo) y garantízalo ahí. Quita los parches que deja sin sentido.
4. Escribe un test del invariante que no necesite navegador, y míralo caer rompiendo la garantía a propósito antes de darlo por bueno.
5. Devuelve el invariante en "invariante" y escríbelo en .fabrica/arreglos.md en una línea que empiece por INVARIANTE:.
El resto de fallos de la lista arréglalos por su causa, no por su síntoma.

${cierre}`,
      { label: `rediseño:${ronda}`, phase: 'Arreglar', schema: TRABAJO, model: MODELOS.redisenio, effort: 'high' })
    : await agent(`${marco}
Un evaluador usó el producto y esto no funciona. Arregla la causa de cada fallo, no el síntoma. Si para arreglar uno tendrías que proteger caso a caso algo que debería estar garantizado en un solo sitio, garantízalo ahí.

${detalle}

${cierre}`,
      opts({ label: `arreglo:${ronda}`, phase: 'Arreglar', schema: TRABAJO }))

  if (!fix || fix.estado === 'bloqueado') {
    corte = fix ? `arreglo bloqueado: ${fix.resumen}` : 'el arreglador no devolvió resultado'
    sinEvaluar = !fix
    reanudable = !fix
    break
  }
  ;(fix.decisiones || []).forEach(d => decisiones.push(`arreglo ${ronda}: ${d}`))
  if (fix.invariante) invariantes.push(fix.invariante)

  const previo = ev.commit
  const rojos = estado.fallos.map(f => f.id)
  ronda += 1
  const nueva = replay ? await evaluarReplay(ronda, previo, rojos) : await evaluarFresco(ronda)
  if (!nueva) {
    corte = 'el evaluador no devolvió resultado tras un arreglo'
    sinEvaluar = true
    reanudable = true
    break
  }
  const tocadosAntes = new Set(congelados)
  congelados.clear() // solo con la nueva evaluación en la mano: ella dice si siguen tocados
  if (nueva.commit === previo) log(`Ronda ${ronda}: el arreglo no dejó commit nuevo`)
  ev = nueva
  estado = asentar(ev, ronda, replay)
  const ahora = pendientesDe(estado)
  log(`Ronda ${ronda}: ${ids.length - estado.fallos.length}/${ids.length}, ${estado.bloqueantes.length} bloqueantes (${antes} pendientes → ${ahora})`)
  // Un congelado que sigue tocado después de pedir que se devuelva choca con lo que la versión pide:
  // otra ronda solo lo revertiría y lo volvería a romper. Lo decide una persona.
  const enConflicto = [...congelados].filter(f => tocadosAntes.has(f))
  if (enConflicto.length) {
    corte = `congelados en conflicto con la versión: ${enConflicto.join(', ')} siguen modificados después de pedir que se devolvieran; decide si se liberan o se quita lo que los exige`
    break
  }
  if (ahora >= antes && redisena) {
    corte = 'ni rediseñando bajan los pendientes'
    break
  }
}
if (estado && !corte && pendientesDe(estado)) corte = `se agotaron las ${rondas} rondas`

// ---------- Verificar ----------
// Los checks que el CI del repo correría, sobre el commit evaluado. Un "pasa" del evaluador no ve ruff ni una suite roja.
let checks = null
if (verificacion.length && ev && !incompleta && !sinEvaluar) {
  const r = await agent(`Corres los checks del repo sobre el commit ${ev.commit}, el que se evaluó. No arreglas nada: ejecutas y cuentas.

Comandos, cada uno tal cual desde la raíz del repo:
${verificacion.map(c => '- ' + c).join('\n')}

1. git rev-parse HEAD tiene que dar ${ev.commit}. Si da otro, devuélvelo en "commit" y no corras nada.
2. Si a un comando le falta lo que el CI instala antes (dependencias, node_modules, un entorno virtual), instálalo como lo hace el CI del repo (.github/workflows o equivalente) y córrelo. Si aun así no puede correr, "ejecutado" es false y "salida" dice por qué.
3. La ejecución tiene que ser de verdad: sin cachés que se salten el trabajo (en Gradle, --rerun-tasks o equivalente). Un UP-TO-DATE no es haberlo corrido.
4. Cada comando que salga distinto de 0, córrelo también en la base de la rama principal (git merge-base, en un worktree temporal que quitas al acabar) y pon rojo_en_base.
5. Al acabar, git status --short está como lo encontraste: no commitees ni dejes cambios.

${LIMITES_EJECUTOR}`, { label: 'checks:repo', phase: 'Verificar', schema: CHECKS, model: MODELOS.checks, effort: 'low' })
  checks = r
    ? { commit: txt(r.commit), resultados: verificacion.map((cmd, i) => ({ ...(lista(r.resultados)[i] || { ejecutado: false, exit: -1, salida: 'sin resultado para este comando' }), cmd })) }
    : null
  if (!r) reanudable = true
}
const checksRojos = checks ? checks.resultados.filter(c => c.ejecutado && c.exit !== 0 && !c.rojo_en_base).map(c => c.cmd) : []
const checksSinCorrer = checks ? checks.resultados.filter(c => !c.ejecutado).map(c => c.cmd) : []
// Rojo también en la base: no lo rompió esta versión y no la bloquea, pero se dice.
const checksRojosEnBase = checks ? checks.resultados.filter(c => c.ejecutado && c.exit !== 0 && c.rojo_en_base).map(c => c.cmd) : []

// ---------- Resultado ----------
const todos = Object.keys(hallazgos).map(k => ({ ...hallazgos[k] }))
const fallos = estado ? estado.fallos.map(f => ({ ...f, rondas_en_rojo: rojo[f.id].length })) : []
const bloqueantes = estado ? estado.bloqueantes : []
let motivo = ''
if (incompleta) motivo = 'construcción incompleta'
else if (!ev) motivo = 'sin evaluación'
else if (sinEvaluar) motivo = 'hay un arreglo posterior al commit evaluado'
else if (!ev.arranca) motivo = 'el producto no arranca'
else if (!ev.limpio) motivo = 'se evaluó con cambios sin commitear'
else if (bloqueantes.length) motivo = `hallazgos que bloquean: ${bloqueantes.join(', ')}`
else if (congelados.size) motivo = `ficheros congelados modificados: ${[...congelados].join(', ')}`
else if (verificacion.length && !checks) motivo = 'los checks del repo no devolvieron resultado'
else if (checks && checks.commit !== ev.commit) motivo = `los checks corrieron sobre ${checks.commit || 'un commit sin nombrar'}, no sobre el evaluado`
else if (checksRojos.length) motivo = `checks del repo en rojo: ${checksRojos.join('; ')}`
else if (checksSinCorrer.length) motivo = `checks del repo sin ejecutar: ${checksSinCorrer.join('; ')}`

// Todo lo que el relanzamiento necesita saber. Sin evaluación propia, se devuelve la memoria recibida.
const continuar = {
  desde: ev ? ev.commit : txt(cont.desde),
  rojos: ev ? fallos.map(f => f.id) : lista(cont.rojos),
  reincidentes: ev ? fallos.filter(f => f.rondas_en_rojo >= 2).map(f => f.id) : lista(cont.reincidentes),
  hallazgos: todos.filter(h => h.abierto),
  congelados: [...congelados],
  base,
}

return {
  mergeable: !motivo,
  motivo,
  skill,
  commit_evaluado: ev ? ev.commit : '',
  pasan: ev ? ids.length - fallos.length : null, // null = nadie lo evaluó
  total: ids.length,
  rondas: ronda,
  corte,
  reanudable,
  pendientes,
  sin_integrar: sinIntegrar,
  fallos,
  bloqueantes,
  hallazgos: todos,
  invariantes,
  checks: checks ? checks.resultados : [],
  checks_rojos_en_base: checksRojosEnBase,
  continuar,
  replay: { activo: replay, rojos: rojosReplay, guiones_fragiles: [...fragiles] },
  tareas: hechas,
  decisiones,
}
