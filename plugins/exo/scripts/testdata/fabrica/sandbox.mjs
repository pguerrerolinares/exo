// Ejecuta un script de Workflow sin lanzar agentes: captura cada prompt y responde con un guion o con un objeto generado desde el schema.
// Uso: node sandbox.mjs <script.js> --args '<json>' [--args-string] [--guion <fichero.json>]
import fs from 'node:fs'
import vm from 'node:vm'

const uso = () => {
  process.stderr.write("uso: node sandbox.mjs <script.js> --args '<json>' [--args-string] [--guion <fichero.json>]\n")
  process.exit(2)
}

const argv = process.argv.slice(2)
let ruta = null
let argsRaw = '{}'
let comoString = false
let guionRuta = null
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--args') argsRaw = argv[++i] ?? uso()
  else if (argv[i] === '--args-string') comoString = true
  else if (argv[i] === '--guion') guionRuta = argv[++i] ?? uso()
  else if (!ruta) ruta = argv[i]
  else uso()
}
if (!ruta) uso()

let args
if (comoString) args = argsRaw
else {
  try { args = JSON.parse(argsRaw) } catch { process.stderr.write('--args no es JSON válido\n'); uso() }
}
const guion = guionRuta ? JSON.parse(fs.readFileSync(guionRuta, 'utf8')) : {}

const generar = s => {
  if (!s || typeof s !== 'object') return 'x'
  if (s.enum) return s.enum[0]
  if (s.type === 'object') {
    const o = {}
    for (const k of s.required || []) o[k] = generar((s.properties || {})[k])
    return o
  }
  if (s.type === 'array') return [generar(s.items)]
  if (s.type === 'boolean') return true
  if (s.type === 'integer' || s.type === 'number') return 1
  return 'x'
}

const prompts = []
const logs = []
const agent = async (prompt, opts = {}) => {
  prompts.push({ label: opts.label, phase: opts.phase, agentType: opts.agentType, model: opts.model, prompt })
  if (opts.label in guion) return guion[opts.label]
  return generar(opts.schema)
}
const parallel = thunks => Promise.all(thunks.map(t => Promise.resolve().then(t).catch(() => null)))
const phase = () => {}
const log = m => logs.push(String(m))

const fuente = fs.readFileSync(ruta, 'utf8').replace(/^export\s+const\s+meta\b/m, 'const meta')
const ctx = vm.createContext({ args, agent, parallel, phase, log })
vm.runInContext(`
  const prohibido = n => () => { throw new Error('API prohibida en Workflow: ' + n) }
  Date.now = prohibido('Date.now')
  Math.random = prohibido('Math.random')
  for (const n of ['require', 'process'])
    Object.defineProperty(globalThis, n, { get: prohibido(n), configurable: true })
`, ctx)

let ok = true
let error = ''
let result = null
try {
  const script = new vm.Script(`(async () => {\n${fuente}\n})()`, {
    filename: ruta,
    importModuleDynamically: () => { throw new Error('API prohibida en Workflow: import()') },
  })
  result = await script.runInContext(ctx)
} catch (e) {
  ok = false
  error = String((e && e.message) || e)
}
process.stdout.write(JSON.stringify({ ok, error, result: result ?? null, prompts, logs }) + '\n')
process.exit(ok ? 0 : 1)
