# Arquitectura de exo

> Este documento describe el sistema **tal como está implementado**, derivado
> de la lectura de `engine/src/`, `plugins/exo/`, `engine/kb-template/` y
> `evals/`. Si un dato de aquí contradice el código, manda el código y este
> documento tiene un bug. Lo que cambió y por qué se decidió así no vive aquí:
> ver «Dónde está la historia» al final.
>
> **Qué documentación es viva.** Cuatro ficheros deben ser verdad hoy:
> `README.md`, `docs/arquitectura.md`, `docs/instalacion.md` y
> `docs/backlog.md`. Todo lo que lleva fecha en el nombre y todo
> `docs/superpowers/` son instantáneas (`tier: log` por convención de ruta):
> no se actualizan, se citan con su fecha.

## 1. Qué es exo

exo es un sistema de **memoria persistente para agentes de código**. Su
materia prima es una base de conocimiento (KB): una carpeta de notas Markdown
con frontmatter YAML, versionada con git, donde una persona —o el propio
agente— va destilando decisiones, aprendizajes y estado de proyectos. exo
indexa esa carpeta en SQLite (texto completo + embeddings semánticos), la hace
buscable en milisegundos, y **empuja** el contexto relevante al agente en el
momento en que lo necesita: el contrato de memoria al arrancar la sesión, las
reglas duras del dueño y del proyecto en cada turno, y un bloque por perfil al
lanzar subagentes. El agente no tiene que acordarse de buscar.

El problema que resuelve es concreto: un agente de código arranca cada sesión
sin memoria, y «guárdalo en una nota» solo funciona si algo garantiza que esa
nota vuelve al contexto después. exo cierra el ciclo entero: escribir con
disciplina (rutas, gates contra duplicados y contra corromper el canon),
indexar sin daemon, recuperar por búsqueda híbrida léxico+semántica, e
inyectar el resultado mediante hooks del harness del agente. Todo corre en
local: un binario Rust autosuficiente, una base SQLite y un modelo de
embeddings que se descarga una vez.

## 2. Vista de conjunto: tres capas

| Capa | Dónde vive | Qué es |
|---|---|---|
| **thin** | `plugins/exo/` | Plugin para Claude Code: skills de proceso, los agentes `exo:executor` y `exo:consultor`, los hooks de shell (los «reflejos») y un mod (`plugins/exo/hooks/register.ts`) que entrega las reglas duras en cada turno. |
| **engine** | `engine/` | Binario Rust `exo`: indexación, búsqueda, recall, escritura y los gates de la KB. Sin servidor, sin daemon: procesos de vida corta. |
| **thick** | la KB del usuario | Notas Markdown + frontmatter, contrato definido por `engine/kb-template/` (la semilla que `exo init` vuelca). |

El repo es además su propio marketplace de plugin:
`.claude-plugin/marketplace.json` en la raíz sirve `plugins/exo/` directamente
(id `exo@exo`).

```mermaid
flowchart LR
    subgraph agente["Sesión de Claude Code"]
        EV["Eventos de hook<br/>SessionStart · SubagentStart · SubagentStop<br/>PreToolUse · Stop"]
        MODEV["Eventos del mod<br/>session.start · prompt.compose<br/>prompt.submit · turn.complete"]
        SKILLS["Skills /brainstorm … /close<br/>+ agentes executor y consultor"]
    end
    subgraph thin["plugins/exo (capa thin)"]
        SH["scripts/*.sh<br/>estilo-directo · subagent-inject<br/>document-remind · guards"]
        MOD["hooks/register.ts<br/>(mod de reglas duras)"]
    end
    subgraph engine["engine (binario Rust exo)"]
        CLI["init · config · index · rebuild · search · write<br/>recall · targets · rules · budget · lint · ratchet<br/>rotate · doctor · stale"]
    end
    DB[("~/.exo/index.db<br/>SQLite + FTS5 + sqlite-vec")]
    KB[("KB markdown<br/>repo git del usuario")]
    CFG["~/.exo/config.toml"]
    PRE["pre-commit de la KB<br/>kb-precommit.sh"]
    LOG["~/.exo/state/reflex-log.jsonl<br/>~/.exo/state/exo-rules/ss-sid, hb-sid"]

    EV --> SH
    MODEV --> MOD
    SKILLS -->|"invocan el CLI"| CLI
    SH -->|"recall · config · index · rules"| CLI
    MOD -->|"rules --cwd --json"| CLI
    PRE -->|"ratchet --staged · budget · rules --check"| CLI
    CLI --> CFG
    CLI <--> DB
    CLI <--> KB
    SH -->|"additionalContext · decision · rewrite"| EV
    MOD -->|"sección de system prompt<br/>o contexto del prompt"| MODEV
    SH --> LOG
    MOD --> LOG
```

## 3. El engine

### 3.1 Config y precedencia

El engine arranca con `~/.exo/config.toml` (sobreescribible con `$EXO_CONFIG`),
que declara `[kb] path`/`name`, `[index] db` y `[embeddings]
model`/`dims`/`min_similarity` (`engine/src/config.rs`). La precedencia,
resuelta en `main.rs`, es **flag CLI > variable de entorno (`EXO_DB`,
`EXO_KB`) > config > error accionable**: deliberadamente sin defaults
inventados, el error de config ausente nombra el comando que la crea
(`exo init`).

`exo init` tiene dos modos excluyentes:

- **Creación** (`--kb <ruta> --name <nombre>`): valida el nombre (whitelist
  ASCII: es el prefijo de permalink de todas las notas), vuelca la KB semilla
  (los ficheros de `engine/kb-template/`, embebidos en el binario con
  `include_str!`, con `{{KB_NAME}}` sustituido), la versiona con `git init` +
  primer commit (best-effort: sin git la KB funciona igual), la indexa y
  verifica que lo volcado quedó indexado.
- **Adopción** (`--from-basic-memory`): lee `~/.basic-memory/config.json` una
  única vez y adopta una KB ya poblada sin tocar un byte dentro de ella. Es la
  **única** lectura de basic-memory que queda en el engine, explícita y
  borrable (`engine/src/inicia.rs`).

**Feature `cuda`.** El binario puede compilarse con la feature cargo `cuda`
(ort con el execution provider de CUDA, `engine/Cargo.toml`). Solo `exo index`
y `exo rebuild` piden GPU: embeben cientos de trozos de golpe. `search` y el
refresco previo a un recall siguen en CPU, porque embeben un puñado de textos
y arrancar el EP cuesta más de lo que ahorra. Si CUDA no registra, el engine
cae a CPU avisando por stderr. El dispositivo real queda en
`meta.dispositivo_embeddings` y lo lee el check `embeddings_device` de
`exo doctor`.

### 3.2 Pipeline de indexación

`exo index` es incremental, **al invocar, sin daemon**: cada corrida recorre la
KB, compara `mtime` y reindexa solo lo cambiado. `exo rebuild` borra la DB
entera y reconstruye. La lógica vive en `engine/src/indexer.rs::indexa`.

```mermaid
flowchart TD
    GUARD["verifica_modelo<br/>¿el índice se construyó con el modelo<br/>que pide la config? Si no: aborta,<br/>'corre exo rebuild'"] --> WALK
    KB[("KB markdown")] --> WALK["walker::walk_kb<br/>*.md recursivo (case-insensitive),<br/>orden determinista<br/>excluye cualquier entrada que empiece por '.'<br/>incluye archive/"]
    WALK --> MT{"¿mtime igual al<br/>de la tabla notas?"}
    MT -->|"sí"| SKIP["saltada<br/>(ni parseo ni modelo)"]
    MT -->|"no"| PARSE["nota::parsea_nota<br/>frontmatter YAML + cuerpo"]
    PARSE -->|"YAML inválido o<br/>sin permalink:"| WARN["aviso stderr que distingue<br/>YAML inválido de sin permalink;<br/>contador 'unreadable' del envelope<br/>(jamás se genera uno)"]
    PARSE -->|"con permalink"| TX
    subgraph TX["transacción por nota (rollback si falla a mitad)"]
        NOTAS["upsert en notas<br/>permalink, ruta, titulo, mtime,<br/>git_epoch (último commit git, no mtime)"]
        FTS["notas_fts (FTS5)<br/>titulo + cuerpo completo"]
        AR["aristas::reindexa_aristas_de_nota<br/>extrae wikilinks del cuerpo"]
        TR["trozos::trocea<br/>bloques markdown, empaquetado<br/>greedy, máx 900 chars, solape 0"]
        CACHE{"¿trozo con texto<br/>idéntico al previo?"}
        EMB["Embedder (fastembed + ONNX)<br/>embed en batch, 1 carga por proceso"]
        VEC["vectores (vec0, float[768])<br/>rowid = trozos.id"]
        NOTAS --> FTS --> AR --> TR --> CACHE
        CACHE -->|"sí"| REUSA["reutiliza el embedding<br/>almacenado (chunks_reused)"]
        CACHE -->|"no"| EMB --> VEC
        REUSA --> VEC
    end
    TX --> DEL["borrado de notas cuya ruta<br/>desapareció del walk<br/>(fts, aristas, trozos, vectores)"]
    DEL --> RES["aristas::resuelve_destinos<br/>pase final: destino_permalink por<br/>título exacto o permalink exacto"]
    RES --> ENV["envelope JSON: indexed, skipped,<br/>unreadable, deleted, chunks_embedded,<br/>chunks_reused"]
```

Decisiones que conviene conocer:

- **El permalink manda y viene del frontmatter.** El indexer jamás genera uno:
  una nota sin `permalink:` se salta con aviso. Generarlos es del write-path.
- **Recencia = git, nunca mtime.** `git_epoch` (fecha del último commit que
  tocó el fichero) es lo que consume el recall; `mtime` es solo detección de
  cambio. Un clone fresco resetea mtimes y no debe resetear la recencia.
- **Troceado** (`engine/src/trozos.rs`): la unidad es el bloque Markdown
  (separado por línea en blanco o heading ATX); bloques consecutivos se
  empaquetan greedy hasta 900 caracteres por trozo; un bloque que por sí solo
  excede se corta duro; sin solape. Los parámetros salen del sweep de
  calibración sobre el corpus del autor (`evals/retrieval-fase0/results/`) y no
  hay mecanismo de recalibración para otra KB (§7).
- **Cache de embeddings por contenido**: antes de borrar los trozos viejos de
  una nota se leen sus vectores indexados por texto exacto; un trozo cuyo
  texto no cambió reutiliza su embedding sin pasar por el modelo. Editar una
  línea de una nota larga no re-embebe la nota entera.
- **Transacción por nota**: el upsert de `notas` (mtime fresco) y los vectores
  se commitean juntos; un fallo a mitad hace rollback en vez de dejar una nota
  con mtime nuevo y vectores viejos que el incremental saltaría para siempre.
- **Guarda de modelo**: `meta.modelo_embeddings` registra con qué modelo se
  construyó el índice; si la config pide otro, `exo index` aborta y exige
  `exo rebuild`: evita mezclar vectores de dos modelos de la misma dimensión
  en la misma tabla.
- **Un solo walker.** `walk_kb` (index, rebuild, doctor) y `walk_kb_excluyendo`
  (lint, budget) comparten implementación: excluyen cualquier entrada que
  empiece por `.` en cualquier nivel (`.git/`, pero también un fichero suelto
  como `.oculto.md`) y reconocen `.md` sin distinguir mayúsculas. `archive/`
  **se incluye**: solo se excluyen los dotdirs.

### 3.3 Esquema de la base de datos

`engine/src/schema.rs`, un solo fichero SQLite (`~/.exo/index.db` por defecto).
La conexión (`engine/src/lib.rs`) se abre siempre en modo WAL con
`busy_timeout` de 5 s: el hook de cierre que indexa y el de arranque que lee
pueden solaparse.

| Tabla | Contenido |
|---|---|
| `notas` | Una fila por nota: `permalink` (PK), `ruta` relativa, `titulo`, `tipo`, `mtime`, `git_epoch`. |
| `notas_fts` | FTS5 sobre `titulo` + `cuerpo` (más `permalink` sin indexar; tokenizer `unicode61`, `/` como tokenchar para que los permalinks sean buscables). |
| `aristas` | Grafo de wikilinks: `origen`, `destino_texto` (literal, incluida la forma `destino\|alias`), `destino_permalink` (resuelto, o NULL si el destino no existe: tolerado). |
| `trozos` | Chunks del cuerpo: `permalink`, `orden`, `texto`. |
| `vectores` | Tabla virtual `vec0(embedding float[768])` de sqlite-vec; `rowid` = `trozos.id`. |
| `meta` | Procedencia del índice: `kb_root`, `modelo_embeddings`, `dims_embeddings`, `dispositivo_embeddings`. |

### 3.4 Embeddings: qué modelo y por qué

El modelo por defecto (el que `exo init` graba en la config) es
**`jinaai/jina-embeddings-v2-base-es`**, 768 dimensiones, **pineado a un sha
concreto de HuggingFace** (`REVISION_JINA_ES` en `engine/src/lib.rs`). Los
motivos, tal como los declara el código:

- Es un modelo bilingüe con foco en español: la KB y el producto entero están
  en español, y es el modelo con el que se midió la línea base del eval de
  retrieval (§6), así que los números son comparables.
- El pin de revisión existe porque `main` es una referencia móvil: si el repo
  de HF se re-sube, los embeddings cambian en silencio y el índice deja de ser
  comparable con la línea base. Un modelo distinto configurado por el usuario
  funciona, pero resuelve `main` y el engine lo avisa por stderr.
- Se carga vía fastembed como `UserDefinedEmbeddingModel` (fastembed no trae
  variante para el jina-es), descargando de HF el ONNX (~0,6 GB) más los
  ficheros de tokenizer, con pooling `Mean` explícito. fastembed normaliza los
  embeddings a norma unidad. La DDL de `vectores` usa la métrica por defecto
  de vec0 (L2), que en el C vendorizado de sqlite-vec devuelve L2 **llana**
  (`||a-b||`, no al cuadrado, pese al nombre de `l2_sqr_float`). Para vectores
  unitarios `cos = 1 − ||a-b||²/2`, así que la función que usa el buscador
  (`buscador::similitud_desde_l2`, `1 − ||a-b||/2`) es monótona en el coseno
  pero **no es el coseno**. El umbral `min_similarity` se compara en esa
  escala propia: 0.40 equivale a un coseno real ≈0.28, y dos textos sin
  relación quedan en torno a 0.29.
- El modelo se carga **una vez por proceso**, perezosamente
  (`con_embedder_de_proceso`): un `exo index` sin cambios no lo paga.

### 3.5 Búsqueda: modos, fusión y parámetros sellados

`exo search` tiene tres modos (`--type fts|vector|hybrid`, **default
`hybrid`**), implementados en `engine/src/buscador.rs`. Todos devuelven
resultados **a nivel de nota** (`type: "entity"`), nunca de trozo. `fts` es el
modo léxico barato, sin cargar el modelo; `hybrid` es el medido.

Constantes sellados (cada una vive como constante en el código; las cifras de
la calibración están en los verdicts de §6):

| Constante | Valor | Dónde |
|---|---|---|
| `MIN_SIMILARITY_SELLADO` | 0.40, escala interna (no coseno) | `main.rs`. Default de `search --type hybrid` y de `recall --query`; lo escribe `exo init` en una config nueva. `search --type vector` explícito cae a `[embeddings] min_similarity` de la config |
| `BONUS_SELLADO` | 0.0 | `main.rs`, sobreescribible con `--bonus` |
| `ESCALA_FTS_SELLADA` (β) | 0.6 | `main.rs`, sobreescribible con `--fts-scale` |
| Candidatos por canal (`K_C`) | 50 | `buscador.rs` |
| Peso del título en BM25 | ×5 (`bm25(notas_fts, 5.0, 1.0)`) | `buscador.rs` |
| Ventana KNN | `max(64, 8·limite)`, ×4 hasta que basta | `buscador.rs` |
| Trozo | 900 chars, solape 0 | `trozos.rs` |

```mermaid
flowchart TD
    Q["query"] --> FTSQ["prepara_query<br/>tokens entre comillas, unidos con OR<br/>(guiones, acentos y / no rompen MATCH)"]
    FTSQ --> FTS["busca — canal FTS<br/>MATCH sobre notas_fts,<br/>score = −bm25, hasta K_c = 50 candidatos"]
    Q --> EMBQ["Embedder: embed de la query<br/>(mismo modelo que el índice)"]
    EMBQ --> KNN["KNN por consulta<br/>ventana k = max(64, 8·limite),<br/>crece ×4 hasta que basta"]
    KNN --> SIM["similitud = 1 − L2/2 (monótona en coseno,<br/>NO coseno exacto)<br/>filtro min_similarity"]
    SIM --> AGG["agregación trozo→nota:<br/>la nota puntúa como su MEJOR trozo"]
    FTS --> NORM["normaliza_fts (por query)<br/>f = β · f_raw / f_max — el top-1<br/>FTS vale exactamente β"]
    AGG --> FUS["fusiona (por UNIÓN de permalinks)<br/>score = v + f + bonus·min(v,f) (CombSUM)"]
    NORM --> FUS
    FUS --> ORD["orden desc, desempate determinista<br/>por permalink, truncado a --limit<br/>DESPUÉS de fusionar"]
    ORD --> OUT["envelope JSON schema_version 2:<br/>permalink, type, score, path<br/>+ warnings (arm vector inerte/parcial)"]
```

- **fts**: FTS5 puro, tokens unidos con OR, score `-bm25` (mayor = mejor).
  Query sin hits = éxito con lista vacía, no error.
- **vector**: embed de la query + KNN con ventana adaptativa
  (`busca_vector_con_embedding`): pide `max(64, 8·limite)` vecinos y
  multiplica por 4 hasta que hay `limite` notas distintas sobre el umbral o
  se agota el corpus. El resultado es idéntico al exhaustivo (test
  `equivalencia_exacta_contra_exhaustiva`). Agregación trozo→nota por máximo.
- **hybrid**: los dos canales fusionados por unión con **CombSUM**,
  `v + f + bonus·min(v,f)`. Con el `bonus` sellado a 0.0 es `v + f`. Un
  candidato que solo aparece en un canal puntúa con el otro a cero.
- **Salidas.** La humana son cuatro columnas separadas por tab (`permalink`,
  `type`, `score` con 4 decimales, **ruta absoluta**) y necesita la raíz de la
  KB (`--kb`, `$EXO_KB` o config). El `--json` emite el envelope de §3.9: los
  resultados cuelgan de `.data.results[]` (`.data` es un objeto, no un array)
  y cada uno trae `permalink`, `type`, `score` y `path`, esta **relativa** a la
  raíz. Cuando el índice no tiene la ruta de un permalink, la humana imprime
  `(sin-ruta:rebuild)` y avisa por stderr; el envelope pone `path: null`.
- **Avisos de degradación**: si `vectores` está vacía o a medio poblar
  respecto a `trozos`, el envelope lleva `warnings` («arm vector INERTE» /
  «cobertura vectorial PARCIAL») y se imprimen por stderr: un hybrid que en
  realidad es FTS puro no puede pasar desapercibido.

### 3.6 Recall: servir contexto

`exo recall` (`engine/src/recall.rs`) es la pieza que consumen los hooks. Tres
formas:

- **Arranque** (sin `--query`): notas con `tier: core` en el frontmatter
  (releído del `.md` en disco: el índice no persiste `tier`) más las `--limit`
  notas más recientes por `git_epoch`. Una línea por nota.
- **Arranque con contenido** (`--content`, opcionalmente `--note <permalink>`):
  vuelca el **cuerpo** de la nota pedida (o de todas las `tier: core`) más la
  lista de actividad reciente. Qué nota es «la de arranque» lo decide el
  consumidor, no el engine.
- **Consulta** (`--query`): `busca_hybrid` con los parámetros sellados. Sale
  una lista donde cada hit lleva su score y el fragmento del cuerpo que casa
  con la query (`snippet()` de FTS5, ~200 bytes). Si la nota entró solo por
  vector, lleva su primer trozo. No hay umbral de abstención: el score absoluto
  no separa una query sin respuesta de una con ella, y el agente decide qué
  abre.

Contratos transversales: presupuesto duro de salida (`--cap-bytes`, default
2048, trunca por **líneas enteras**, nunca una nota a medias, con aviso por
stderr); `--refresh` reindexa incrementalmente antes de servir (barato si nada
cambió: un `stat` por fichero y cero carga del modelo; es lo que sustituye al
watcher en background de otros sistemas); recall vacío = exit 1, para que el
consumidor gatee por código de salida.

### 3.7 Write-path

`exo write` (`engine/src/escritor.rs`) es **file-first**: escribe el Markdown
de la KB y nada más. No commitea (eso es del agente, commit scoped por rutas)
y no indexa (lo absorbe el `--refresh` del recall siguiente).

- `write new --dir <carpeta> --title <título> --from <fichero|->`: crea la
  nota con frontmatter completado (`permalink`, `title`, `type`, y `tier` solo
  si llega `--tier`; solo las claves que falten, el YAML del autor se
  preserva literal). `tier` y `tags` no se inventan: si la nota escrita no los
  lleva, no se rechaza, pero se declaran en `frontmatter_missing` del envelope
  y por stderr. Permalink `<nombre-kb>/<dir>/<slug>`, escritura atómica
  (temporal + rename). Antes de tocar disco corre el **dup-gate**: solape de
  tokens (Jaccard) entre el slug nuevo y los permalinks indexados, umbral 0.6
  (`UMBRAL_DUP`). Es deliberadamente léxico y no semántico: el umbral del
  retrieval está calibrado para «tráeme contexto», no para «esto ya existe»,
  y como gate producía falsos rojos; además no carga el modelo, así que no
  añade segundos al cierre de sesión.
- `write append <permalink> --from <fichero|->`: anexa al final de una
  bitácora **sin releerla** (`O_APPEND`, solo inspecciona la cola y la
  cabecera). Rechaza si el destino no es `tier: log` (el anti-patrón medido
  de la KB original era anexar deltas al canon) y si la cabecera `## ` del
  cuerpo ya está en la nota (re-append duplicado). `--create` crea la bitácora
  si no existe, con `tier: log` y `tags: [bitacora]`.

Un gate rechazado no es un error: sale con **exit 3** (frente al 1 de error
real), con el detalle en el envelope, y `--force` es la vía de excepción, que
queda registrada (`forced: true`) para ser auditable.

**Gate de secretos.** `write new` y `write append` (también `append --create`)
rechazan, antes de tocar disco, un cuerpo con un secreto reconocible
(`engine/src/secretos.rs`, detector determinista sin entropía). Dos niveles:
el **A** bloquea (`github-token`, `gitlab-token`, `slack-token`,
`aws-access-key`, `sk-key`, `private-key`, `url-credentials`, `bearer-jwt`,
`card-number`: prefijo conocido, cabecera PEM, credencial en URL, Bearer/JWT o
tarjeta con Luhn válido); el **B** (`generic-assignment`, del tipo
`password=valor`, y `card-number` en grupos sin palabra de pago en la línea,
que pasa Luhn por azar en listas de números) no bloquea nunca, porque las
reglas genéricas dan demasiados falsos positivos sobre prosa. Una referencia
(`$VAR`, `${VAR}`, `%VAR%`), un placeholder (`<TOKEN>`, `YOUR_KEY_HERE`) o una
credencial de juguete (usuario = contraseña, `password`, `changeme`…) no es
secreto (#330). Se informa en `exo secrets` (línea
`aviso:` y recuento) y, con exit 0, el pre-commit lo reenvía a stderr (§3.8);
`exo write` no lo avisa. Un nivel A sale con **exit 3** y `reason:
"secret"` en el envelope, con `rule`, `line` y una muestra enmascarada; el
valor nunca se imprime. El único escape es la marca literal `exo:allow-secret`
en la propia línea (grepeable en la KB). **`--force` no salta este gate**:
es un bit que apaga todos los gates sin decir cuál, y un write forzado
chocaría después con el pre-commit sin salida propia.

### 3.8 Gates de la KB

Seis comprobaciones sobre la KB, todas con el mismo contrato: imprimen el
informe entero y luego gatean con **exit 3** si hay hallazgos.

| Gate | Qué vigila | Notas |
|---|---|---|
| `exo budget` | Bytes por nota según su tier: `core` 8.500 B, `stable` 12.500 B, `log` sin techo (`engine/src/presupuesto.rs`). Una nota sin tier válido también falla | Lo impone el engine, no es solo contrato editorial |
| `exo ratchet` | Que ningún techo de tamaño declarado suba respecto al último commit. Los sellos viven en `.kbx-ratchet.json` en la raíz de la KB | `--seal` los escribe (atómico, `min(sello, declarado)`); `--staged` juzga el índice de git en vez del working tree. Sin historia de git se abstiene con exit 0 |
| `exo lint` | Salud de la KB: `orphan`, `bad_frontmatter`, `broken_link`, `duplicate_dir`, `budget_exceeded`, `index_stale` | `--baseline <otra-raíz>` compara contra otro árbol (p. ej. el checkout principal) y gatea solo por hallazgos nuevos; construye un índice en memoria, sin embeddings ni `--db` |
| `exo rules --check` | Que ninguna nota supere el máximo de 10 reglas duras en su bloque de arranque (§4.2; las que llevan `cuando:` no cuentan) | Ignora `--cwd` y no invoca git. `--coverage` es el informe de cobertura por nota (con el recuento `puntero`/`juicio`/`sin_check` de las sublíneas `check:` de cada regla); solo informa, sale 0 |
| `exo secrets` | Secretos de nivel A/B (§3.7) en la KB (`--kb`) o solo en las líneas añadidas del índice (`--staged`); `--json` para máquinas | Exit 0 limpio (también con solo avisos de nivel B), 3 con algún hallazgo de nivel A, 1 error real. Una línea por hallazgo `<ruta>:<línea> <regla> <muestra>` y un resumen final |
| `plugins/exo/scripts/kb-precommit.sh` | Compone los anteriores en el pre-commit de la KB | Ver abajo |

`kb-precommit.sh` se instala por symlink en `<kb>/.git/hooks/pre-commit`. Juzga
el **índice de git**, no el working tree: corre `exo ratchet --staged`, corre
`exo budget` y `exo rules --check` sobre un snapshot materializado con
`git checkout-index` (así una nota que otra sesión edita a medias en el disco
no bloquea este commit), comprueba el frontmatter de lo staged (`tier`
siempre; `tags` solo en notas nuevas) y corre `exo secrets --staged` sobre la
KB (necesita el índice, no el snapshot), que mira solo las **líneas añadidas**:
una deuda vieja no bloquea todos los commits (la cubre `exo secrets --kb` a
mano); un renombre puro (`git mv`) tampoco añade líneas. Limitación: una clave
PEM cuya cabecera se añade sobre un cuerpo que ya existía no se detecta, porque
la regla necesita cabecera y cuerpo como líneas añadidas contiguas. Con exit 0,
el hook imprime en stderr los avisos de nivel B y el recuento de líneas
permitidas por la marca; sin ninguno de los dos no imprime nada. El hook no se corta en el primer gate que falla: acumula y muestra
todos los motivos; un commit bloqueado solo por secretos dice cómo salir
(marcar la línea con `exo:allow-secret`). Es **fail-closed**: sin un `exo`
ejecutable, el commit se bloquea; el escape consciente es `git commit
--no-verify`. Si el engine es anterior a `rules --check` o a `secrets` (exit 2 de clap),
avisa y no bloquea por esa parte. `exo doctor` tiene el check `kb_precommit_hook` para saber si
está instalado.

El resto de subcomandos de mantenimiento: `exo rotate` divide una bitácora
`tier: log` en frío (a `archive/log/`) y caliente (default 40.960 B), solo el
nivel superior de `log/`, y el archivo se nombra por el rango de fechas de las
cabeceras `## ` que contiene. `exo stale` puntúa la urgencia de actualización
de cada nota (edad del último commit, grado en el grafo, tier). `exo targets`
lista las notas candidatas a tocar para un tema, con tier, tamaño, cabeceras y
último commit.

### 3.9 Superficie de CLI y contrato de salida

Extraída del parser de clap (`engine/src/main.rs`); `exo <cmd> --help` es la
fuente de verdad de los flags.

| Comando | Qué hace | Flags principales |
|---|---|---|
| `exo init` | Crea `~/.exo/config.toml`; en modo creación vuelca y versiona la KB semilla e indexa | `--kb`, `--name`, `--from-basic-memory`, `--force`, `--json` |
| `exo config` | Emite la config efectiva con rutas expandidas (existe porque jq no lee TOML) | `--json` |
| `exo index` | Indexado incremental por mtime | `--db`, `--kb`, `--json` |
| `exo rebuild` | Borra la DB y reconstruye desde cero | `--db`, `--kb`, `--json` |
| `exo search <query>` | Búsqueda FTS / vector / hybrid | `--type` (default `hybrid`), `--limit` (10), `--min-similarity`, `--bonus`, `--fts-scale`, `--db`, `--kb`, `--json` |
| `exo write new` | Nota nueva con dup-gate | `--dir`, `--title`, `--from`, `--tier`, `--force`, `--db`, `--kb`, `--json` |
| `exo write append <permalink>` | Append a bitácora con gate de tier | `--from`, `--create`, `--force`, `--db`, `--kb`, `--json` |
| `exo recall` | Bloque de arranque o consulta híbrida | `--query`, `--limit` (5), `--cap-bytes` (2048), `--content`, `--note`, `--refresh`, `--min-similarity`, `--db`, `--kb`, `--json` |
| `exo targets <tema>` | Candidatas de la KB para un tema. Solo lectura | `--limit` (10), `--db`, `--kb`, `--json` |
| `exo rules` | Reglas duras del repo del cwd (y las globales), leídas de la KB. Solo lectura; un skip sale con 0 | `--cwd`, `--check`, `--coverage`, `--kb`, `--json` |
| `exo budget` | Gate de presupuesto de bytes por tier (exit 3) | `--kb`, `--json` |
| `exo lint` | Gate de salud de la KB (exit 3) | `--db`, `--kb`, `--baseline`, `--json` |
| `exo ratchet` | Gate del trinquete de techos (exit 3) | `--kb`, `--seal`, `--staged`, `--json` |
| `exo secrets` | Busca secretos en la KB o, con `--staged`, solo en las líneas añadidas del índice | `--kb`, `--staged`, `--json` |
| `exo rotate` | Rota una bitácora `tier: log` a frío/caliente. Dry-run sin `--apply` | `--hot-bytes` (40960), `--apply`, `--kb`, `--json` |
| `exo stale` | Urgencia de actualización por nota. Solo lectura | `--now`, `--db`, `--kb`, `--json` |
| `exo hook <harness> <evento>` | Procesa un evento de herramienta de un agente: lee su JSON por stdin y escribe la respuesta por stdout. Harnesses `claude` y `codex` (eventos como `SessionStart`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop`; los de Codex en §4.3.1); cualquier otro valor se ignora. **Siempre sale con 0** | – (sin flags; lo invoca la config de hooks del agente) |
| `exo doctor` | Preflight de **entorno** (la máquina), frente a `lint`, que es de la KB. 17 checks, el último `rules_coverage` (§4.2); cada uno reporta el artefacto que miró y los que no aplican salen como `na`. Emite el informe entero y luego gatea (exit 3 si hay algún `fail`; los `warn` no gatean) | `--db`, `--kb`, `--json` |

Idioma de la ayuda: los textos de producto y los errores propios van en
español; el cromo que pinta clap (`Usage:`, `Options:`, `Commands:`…) y los
metavars (`--limit <LIMIT>`) se quedan en inglés. Los flags largos y las
claves de los envelopes JSON están en inglés; los identificadores de código de
`engine/src/` (módulos como `buscador`, `trozos`, `aristas`, `escritor`,
`reglas`, `trinquete`) están en español, y la convención aplica a módulos
nuevos sin forzar renames masivos.

Contrato de salida común: con `--json`, stdout lleva **exclusivamente** el
envelope `{"schema_version": 2, "command": …, "data": …}` en una línea; todo
lo humano y los avisos van a stderr. Los consumidores gatean por exit code
(0 ok, 1 error, 3 gate rechazado), jamás parseando `data`.

## 4. El plugin

`plugins/exo/` es la capa que conecta el engine con el agente. Cuatro piezas:
hooks (`exo hook` y los `.sh` restantes), un mod, skills y agentes. Los hooks se cablean en
`plugins/exo/hooks/hooks.json`; el número de comandos cableados lo vigila
`scripts/test-docs-vivos.sh` contra las tablas de los README, no se repite aquí.

### 4.1 Qué se inyecta y cuándo

Hay tres momentos en que el plugin empuja contexto al agente. Cada uno tiene su
tope en bytes y su fuente.

| Evento | Script / mod | Tope | Fuente y contenido |
|---|---|---|---|
| `SessionStart` | `exo hook <h> SessionStart` | **1.500 B** (`BLOQUE_CAP`) | Pide al engine el core-index con `--cap-bytes 6144` y se queda **solo con la sección `## Contrato de memoria`**. Le suma los avisos (superpowers habilitado a la vez que exo, gate de `/document` pendiente, reglas ambiguas/vacías/recortadas, engine desactualizado). El corte es por el final: los avisos caen antes que el contrato. La reafirmación de reflejos tras una compactación va fuera de ese tope |
| `SessionStart` | `estilo-directo.sh` | Sin tope en código; hoy 509 B | Texto estático de `plugins/exo/scripts/estilo-directo.md`. No depende del engine ni de la KB |
| Cada turno (`prompt.compose`; `prompt.submit` como alternativa) | mod `register.ts` | Máximo 10 reglas por lista (dueño y proyecto), sin tope en bytes | `exo rules --cwd <cwd> --json`: las dos listas, «Reglas duras del dueño» primero. Entran como sección de system prompt de scope `session` (compose) o como contexto del prompt (submit) |
| `SubagentStart` | `subagent-inject.sh` → `compose-inject.sh` | **3.072 B** para el bloque entero | Un perfil por `agent_type` (`plugins/exo/scripts/inject-profiles.json`), con las reglas duras justo tras la cabecera |

Lo que **no** llega al agente principal al arrancar: la actividad reciente, la
sección `## Cores` y el resto del mapa del core-index. Existía un hook de
recall en cada prompt del usuario que se borró: traía la nota fuente de la
regla en 3/40 tareas y costaba +22 % de tokens de entrada
(`evals/ablacion-k/verdict-etapa1.md`). La búsqueda queda a demanda
(`exo search` y el guard search-first de `exo hook`).

**Perfiles de `SubagentStart`.** Reciben reglas solo los perfiles `reducido` y
`ejecucion`. El tope de 3.072 B es único y las reglas van primero: se llevan
lo que dejan la cabecera y el canario de medición, y la doctrina o los
`## Cores` se quedan con lo que sobre, recortados por líneas enteras (evento
`inject-truncated`). Antes era al revés, y un `## Cores` largo dejaba al
ejecutor con 1 de 15 reglas (#278). Si ni así caben, se recortan primero las
globales y solo después las de proyecto, y queda un evento
`inject-rules-truncated`, que vigila `/distill` (paso 1b).

| Perfil | `agent_type` | Con reglas | Sin reglas |
|---|---|---|---|
| `reducido` | `exo:executor`, `exo:consultor`, `workflow-subagent` | `## Cores` del core-index | `## Cores` + rutas reales de la KB |
| `ejecucion` | `general-purpose`, `claude` | doctrina de `executor.md` (800 B) | doctrina + `## Doctrina compacta` (550 B) + rutas |
| `divergente` | `Explore`, `Plan` | no recibe reglas | doctrina + rutas |
| `doctrina` | el resto (`_default`) | no recibe reglas | doctrina |

Subagentes de profundidad > 1 (`spawnDepth`) no reciben inyección.

### 4.2 Reglas duras, de punta a punta

Una regla dura es una regla del dueño que debe estar en el contexto del agente
en cada turno, no solo cuando alguien la busca. El recorrido completo:

```mermaid
flowchart TD
    NOTA["Nota de proyecto en la KB<br/>sección '## Reglas duras', bullets '- '<br/>máximo 10"]
    GLOB["core/reglas-duras.md<br/>sección '## Reglas duras'<br/>globales, máximo 10"]
    RULES["exo rules --cwd --json<br/>proyecto: slug > repos: > nombre de fichero<br/>+ global"]
    NOTA --> RULES
    GLOB --> RULES
    RULES --> MODR["mod register.ts<br/>prompt.compose en cada turno"]
    RULES --> SS["exo hook (SessionStart)<br/>resuelve y deja ss-sid"]
    RULES --> CI["compose-inject.sh (SubagentStart)<br/>reducido y ejecucion, 3072 B"]
    MODR -->|"sección de system prompt<br/>o fallback prompt.submit"| AG["Agente principal"]
    MODR -->|"deja hb-sid"| HB["~/.exo/state/exo-rules/hb-sid"]
    SS -->|"ss-sid"| WIT
    HB --> WIT["document-remind.sh (Stop)<br/>testigo: compara ss con hb"]
    WIT -->|"aviso si no entregó"| AG
    CI --> SUB["Subagente"]
    RULES -.->|"--check"| PRE["kb-precommit.sh<br/>bloquea más de 10"]
```

- **La nota.** `exo rules` busca la nota del proyecto por el basename del repo
  git del cwd (el del checkout principal, vía `git-common-dir`: los worktrees
  comparten nota; sin distinguir mayúsculas), con este orden de rango: `slug` en el frontmatter > último segmento de una
  entrada de `repos:` (`owner/nombre`) > nombre de fichero hasta ` — `. Dos
  notas al mismo rango son `ambigua`. Las reglas son los bullets `- ` de la
  sección `## Reglas duras`; cualquier otra línea no vacía se ignora y se
  devuelve en `ignored_lines`. Una regla con sublínea `cuando: <disparador>`
  válida (`shell <regex>`, `fichero <regex>` o `agente`) no va en `rules` ni
  cuenta para el máximo: sale en `triggered` y la entrega el guard
  `regla-cuando` en `PreToolUse`, sola y una vez por sesión y agente, cuando
  la llamada casa (gramática en `plugins/exo/README.md`). Un `cuando:` que no
  vale deja la regla en `rules` y sale en `invalid_triggers`. Un skip (`sin_git`, `sin_nota`, `ambigua`,
  `sin_seccion`, `seccion_vacia`) no es un error: sale con 0.
- **Las globales** viven en `core/reglas-duras.md`, misma sección. Se devuelven
  siempre en `data.global`, aunque el proyecto sea un skip. El fichero es
  opcional: `exo init` lo siembra vacío.
- **El máximo.** Cada lista se recorta a 10 (`CAP` en `engine/src/reglas.rs`);
  `truncated` cuenta lo recortado. El 10 sale de los evals de dilución
  (`evals/techo-reglas-3/verdict.md`): con 20 reglas en el system prompt, una
  regla mecánica se sigue cumpliendo. `exo rules --check` lo gatea y
  `kb-precommit.sh` lo corre en cada commit de la KB.
- **El mod.** `register.ts` escucha `session.start` (siembra un latido
  provisional), `prompt.compose` (consulta `exo rules` y añade la sección
  `exo:reglas-proyecto` al system prompt), `prompt.submit` (alternativa: añade
  el bloque al contexto del prompt) y `turn.complete`. El canal `submit`
  existe porque en cuentas Team/Enterprise un guard de la plataforma intercepta
  `prompt.compose`: la opción de plugin `composeHook` (default `true`) lo
  desregistra, y el mod también pasa a `submit` solo si no ve vivo el canal
  compose. Nunca lanza: cada fallo se rinde a un latido de error.
- **El testigo.** Dos ficheros por sesión en `~/.exo/state/exo-rules/`:
  `ss-<sid>` (lo que `exo hook` resolvió al arrancar) y `hb-<sid>` (lo que
  el mod entregó, con su canal: `compose`, `submit` o `none`). En el `Stop`,
  `document-remind.sh` los compara y avisa con un `systemMessage` si el mod no
  cargó, si ningún canal entregó o si entregó distinto de lo que el engine
  dice; si difieren pero el engine confirma al latido, asume que la KB cambió
  a mitad de sesión y calla. Un aviso por sesión. Entrega solo por `submit`
  (política de la org) es un aviso aparte, una vez al día.
- **Subagentes.** `compose-inject.sh` resuelve las mismas dos listas con el
  `cwd` del payload y las entrega según el perfil (§4.1).
- **Vigilancia.** `plugins/exo/scripts/cobertura-reglas.sh` cruza lo declarado
  (`exo rules --coverage`: `ok`, `al_cap`, `excede`, `sin_seccion`,
  `seccion_vacia`, y `anexo` para las notas con `anexo: true`; más, por nota y en total, cuántas reglas declaran `check:` a una ruta, `check: juicio` o nada) con los repos donde hubo sesiones y `exo rules` no entregó
  (eventos `project-rules-skip` del reflex-log). Lo corre `/distill`.

### 4.3 Reflejos y guardrails

Los hooks (`exo hook` y los `.sh` restantes) son los «reflejos»: guardrails deterministas que activan el
conocimiento en el punto de acción. Invariantes reales de todos ellos:
**abstención por defecto** (sin `jq`, sin engine o ante un payload ilegible
callan) y **logging best-effort** a `~/.exo/state/reflex-log.jsonl` que nunca
rompe lo que instrumenta, para medir falsos positivos a posteriori. No son
«never-block»: bloquean o deniegan exactamente los que la tabla marca.

| Reflejo | Evento / matcher | Script | Efecto | Tope |
|---|---|---|---|---|
| Recall de arranque | `SessionStart` | `exo hook <h> SessionStart --min <ENGINE_MIN>` | **Inyecta** el contrato de memoria y avisos (§4.1); `systemMessage` visible si hay anomalía de reglas. Ante índice ausente, engine bajo `--min` o bloque vacío/sin la frase-guarda `Contrato de memoria`, cae a un texto embebido y deja un evento con la razón (`no-index`, `engine-stale`, `empty`, `truncated`, `no-contract`); sin el binario `exo` no hay hook | 1.500 B |
| Estilo directo | `SessionStart` | `estilo-directo.sh` | **Inyecta** una directiva de estilo fija | – |
| Inyección a subagentes | `SubagentStart` | `subagent-inject.sh` | **Inyecta** el bloque por perfil (§4.1) | 3.072 B |
| Captura de sesión | `Stop`, `SessionEnd`, `SessionStart`; `PostToolUse` | `exo hook claude <evento>` | **Efecto lateral** (guards captura, captura-cierre, captura-arranque, marca-kb): ver el flujo bajo la tabla | – |
| Reindexado | `Stop` | `exo hook <h> Stop` | **Efecto lateral** (guard `Index`): lanza `exo index` desacoplado (`process_group(0)` en Unix, `DETACHED_PROCESS` en Windows) para sobrevivir al kill del process group; no habla con el agente | – |
| Testigo y recordatorio | `Stop` | `document-remind.sh` | **Aviso** (`systemMessage`): el testigo de reglas (§4.2) y el recordatorio de `/document` si hubo trabajo real. El texto depende de los centinelas de captura: con captura activa anuncia el apunte automático, con la sesión ya documentada a mano (`kb-escrita.ok`) calla; deja `document-remind` en el reflex-log con `variante=clasico\|captura\|callado` | 1 por sesión cada uno |
| Despertar de olas SDD | `Stop` | `sdd-wake-guard.sh` | **Block**: con un ledger SDD tocado en las últimas 6 h, tareas de fondo vivas y ningún cron, bloquea el cierre y pide un `CronCreate` one-shot (`skills/orchestrate/despertar.md`). Cubre un hueco del harness: el aviso de fin de una tarea de fondo de un teammate idle no reinvoca a nadie | No en subagentes; no si `stop_hook_active` |
| Delegar decisión | `Stop` | `delegar-decision.sh` | **Block**: si el último texto del turno es propuesta + «¿te parece?» y no hubo `Agent`/`Task` en el segmento ni `exo:consultor` desde el último mensaje humano (el aviso de fin de un subagente abre segmento), pide lanzar el consultor o el ejecutor, o en modo libre decidir y dejar el `Ruling`. Si la pregunta es del usuario, el cierre lleva `[reserva: externo\|irreversible\|re-scope\|hecho-del-usuario\|pedido]` en cualquier parte | 1 bloqueo por mensaje humano; sin mensaje humano (`-p`/SDK), el segundo Stop (`stop_hook_active`) pasa |
| Fondo propio de subagente | `SubagentStop` | `subagent-bg-guard.sh` | **Block**: un subagente no termina con tareas de fondo propias vivas; la lista le pide `TaskStop` o reportar BLOCKED | No si `stop_hook_active` |
| Orquestador limpio | `PreToolUse` en `WebSearch`, `WebFetch` y la navegación de los MCP de navegador | `clean-orchestrator-research.sh` | **Aviso**: recuerda delegar la investigación web a un subagente. Navegar a localhost/`file:` no cuenta | 1 por sesión; solo el padre |
| Guards de `exo hook` | `PreToolUse` en `Bash`, `PowerShell`, `Agent`, `Task`, `Edit`, `Write`, `NotebookEdit` | `exo hook claude PreToolUse` | **Rewrite** (git -C): `cd X && git <solo-lectura>` pasa a `git -C X …`. **Deny** (zero-residuo): `git add -A`/`--all`/`.` sin pathspec, fuera de `/tmp`. **Deny** (secretos): una clave de forma inequívoca de `secretos.rs` (el gate de `exo write`: prefijos de GitHub/GitLab/Slack/AWS/`sk-` y PEM con cuerpo) en el comando, en lo que escriben `Write`/`Edit`/`NotebookEdit` o en las líneas `+` de `apply_patch`; URL con credenciales, Bearer/JWT, tarjeta y nivel B solo se registran (`secretos-b`). También deniega lo que imprime el entorno entero (`env`, `printenv`, `set`, `export` a secas o `export $(…)`, `/proc/<pid>/environ`, también vía `docker exec` o `ssh`); `env \| grep NOMBRE` y los filtros que solo dejan nombres pasan (`secretos-entorno-deny`). El reflex-log y el journal redactan secretos (`secretos::redacta`). **Ask** (estado-compartido): `git stash` (salvo `list`/`show`/`create`), `checkout --`/`.`/`-f`, `restore` sin `--staged`, `reset --hard`, `clean -f` piden confirmación al usuario; en Bash, lo que solo se cita (comillas, comentarios, heredocs que no recibe un shell) no cuenta. **Deny una vez o aviso** (regla-cuando): una regla dura con sublínea `cuando:` se entrega sola la primera vez que la llamada casa con su disparador en esa sesión y agente; en shell y al lanzar un agente deniega una vez, con `[uso] bloqueo` o sin él (el contexto de un `PreToolUse` llega con el resultado, tarde para un commit), en una edición avisa; corre solo si ningún otro guard dice nada en esa llamada, y tras compactar vuelve a entregar. **Log** (verify, sin avisar al agente): `git commit` de código sin un test verde reciente. **Aviso** (search-first): recuerda `exo search`/`exo targets` antes del primer trabajo sustantivo si no hay búsqueda previa; sin transcript avisa igual | El deny de zero-residuo pasa a log tras 3 seguidos del mismo agente (vuelta atrás); secretos: `exo:allow-secret` en la línea; el ask lo resuelve el usuario; search-first 1 por sesión, solo el padre |
| Journal de `exo hook` | `PostToolUse` y `PostToolUseFailure` en `Bash`, `PowerShell`, `Edit`, `Write`, `NotebookEdit` | `exo hook claude PostToolUse` / `PostToolUseFailure` | **Efecto lateral**: anota cada tool_use en el journal de sesión que leen verify y search-first; si la salida (`tool_response` o `error`) acaba en la línea `exo-red-witness exit=N`, anota además la marca `red exit=N` con el `agent_id` que lee `red-gate.sh` (solo Claude, engine ≥ 0.17) | – |
| Red-gate | `PreToolUse` en `SubagentHandback` | `red-gate.sh` | **Log**: un `exo:executor` que entrega sin ningún testigo `red exit=[1-9]` **de su propio `agent_id`** en el journal de sesión no corrió su RED con `red-witness` (`red-gate`, con `sin-testigo`, `solo-exit-0` o `engine-stale`); si lo hay, `red-gate-ok`. Un `RED: n/a` ya no es abstención: vale con contraste (un testigo exit≠0 y después uno exit=0, la `Verificación` fallando antes y pasando al acabar: `red-gate-ok` con `na-contrastado`); sin él, `red-gate` con `na-sin-contraste`. Promoción a deny pendiente de medir (§7) | – |

Los guards de Bash y search-first dejaron de ser scripts: son `exo hook claude
<evento>` (código en `engine/src/hook/`, matriz guard×harness en `matriz.rs`),
cableados en `hooks.json` con `|| exit 0` y `timeout` 5 para que un `exo`
ausente no bloquee la herramienta. Sus suites viven en `engine/tests/paridad/`
y `engine/scripts/paridad-hook.sh` las compara con un baseline. El digest de falsos positivos de los reflejos lo
produce `plugins/exo/scripts/reflex-fp-review.sh`.

**Captura automática de sesiones.** Cada `Stop` guarda un borrador de la sesión
fuera de la KB; `SessionEnd` lo cierra y lanza, desacoplado, el barrendero
(`exo captura barre`), que promueve los borradores cerrados u ociosos a la
bandeja `log/sesiones-<autor>.md` (tier log) con `escribe_append` y un commit
scoped. Un tramo tiene trabajo si editó algún fichero o si hay commits del autor
del repo del cwd, o de otro repo donde un comando del tramo creó commits
(`git -C <otro> commit`, `cd <otro> && git commit`), alcanzables desde `HEAD` y
dentro del tramo. El journal corta los comandos a 200 B, así que el hook apunta
esos directorios aparte (`git_dirs`, `hook/dirs_commit.rs`); solo leer otro repo
no cuenta. Con el cwd en la propia KB esos commits son memoria manual, y también
un `git -C <kb> commit` si el tramo no hizo nada más. Un tramo sin
trabajo con comandos de shell queda con razón `solo-shell`, contado aparte. El
guard marca-kb anota una marca `kb-escrita` en el journal por cada edición bajo
`log/` de la KB o `exo write new|append` (el barrendero la busca por tramo, y un
tramo marcado es memoria manual, sin apunte) y deja `kb-escrita.ok` junto al
journal la primera vez. Editar otra nota de la KB (una regla, un canon) no marca:
no documenta la sesión, y antes le quitaba el apunte. `exo captura tasa` lee `memoria-log.jsonl` (una línea
por sesión, con denominador «sesiones con trabajo» y numerador «con memoria»)
y también mide con la captura apagada, de modo que da la línea base. La
consolidación al canon es de `/distill` (paso 3b): lee los apuntes añadidos
desde `distill/last`, también los rotados a `archive/log/`, saca las decisiones
del transcript de cada sesión y las lleva al canon con el routing de
`/document`. `exo captura tasa` da la captura por invalidada si un apunte
automático pasa más de 14 días sin consolidar. En la matriz, captura-cierre está `Documentado` en Claude:
el evento sale de la doc de hooks y el golden 2.1.317 no lo trae, así que el
guard actúa pero no se declara observado; si `SessionEnd` no llegara, promueve
la ociosidad. Un borrador con trabajo solo sale de la cola cuando su entrada
está en la bandeja: si la KB no está o la escritura falla, vuelve a
`captura/pendientes/` y lo reintenta el siguiente barrido (a los 7 días se
asienta sin memoria y el borrador queda en `captura/caducados/`).

**`exo hook`, por dentro.** Cada invocación lee el JSON del agente por stdin,
lo normaliza a un evento neutral (adapter `claude`), anota en el journal si es
un `PostToolUse`/`PostToolUseFailure`, ejecuta los guards del evento que la
matriz marca como soportados, combina sus decisiones (deny/bloqueo > rewrite >
aviso > permitir) y escribe la respuesta por stdout. **Siempre sale con 0**,
también ante un payload ilegible, un harness o evento desconocido o un panic
de un guard (se descarta ese guard y se deja rastro en el reflex-log): un
exit distinto de 0 bloquearía la herramienta, y un reflejo nunca rompe lo que
instrumenta. No hay watchdog interno; el límite es el `timeout` 5 del
`hooks.json`.

- **Journal.** Un fichero por sesión, `~/.exo/state/sessions/<harness>-<session_id>.jsonl`;
  `EXO_STATE_DIR` redirige la raíz (`~/.exo/state`). Solo se añaden líneas, una
  por evento canónico (`ts`, tool, comando truncado a ~200 B o rutas, `ok`,
  `agent_id`); `ok` es `false` en un `PostToolUseFailure`, así que un test rojo
  no cuenta como verde. La lectura está acotada a los últimos 2 MiB y cada guard
  lee solo los registros de su propio contexto (`agent_id`: el padre no ve el
  `exo search` de un subagente). Al crear el fichero de una sesión nueva se
  borran los de más de 14 días. Sustituye a la lectura del transcript que
  hacían los `.sh`, que era lo que ataba los guards a Claude.
- **Estado.** Todo el estado de los hooks vive en `~/.exo/state/`
  (`reflex-log.jsonl`, `exo-rules/`, `exo-index.log`, `reflex-inject-canary`,
  `sessions/`), común a Claude y Codex; `EXO_STATE_DIR` mueve la raíz y
  `REFLEX_LOG_FILE` solo el log. El esquema y los ids de reflejo no cambian,
  así que `cobertura-reglas.sh` y `reflex-fp-review.sh` siguen valiendo. El
  primer `SessionStart` migra lo que hubiera en `~/.claude/` (rename, o append
  más `.migrado-<ts>` si existían los dos) y `exo doctor` marca
  `state_residuo` si algo sigue creciendo allí, con el comando para fusionarlo.
- **Dependencias.** `exo hook` no usa bash ni `jq`. Los hooks que siguen siendo
  `.sh` (recall, estilo, `delegar-decision`, `sdd-wake-guard`…) sí los
  necesitan, y en Windows corren bajo Git Bash.
- **Diferencias frente a los `.sh` retirados** (la lista completa está en la spec,
  §6.4): el guard no lee el transcript, así que sin journal o con journal
  ilegible avisa igual; el comando se compara truncado a 200 B (un `exo search`
  pasado ese byte no cuenta y search-first puede avisar de más, una vez por
  sesión); con tools en paralelo el journal puede ir un evento por detrás; y
  tras actualizar a la versión nueva, la primera sesión no ve búsquedas
  anteriores a la instalación.
- **Roadmap multi-harness.** A, el núcleo (`exo hook`, journal, matriz,
  adapter de Claude; spec `2026-11-02-exo-hook-multi-harness-design.md`) y B
  (adapter y plugin de Codex, §4.3.1; spec `2026-11-03-exo-hook-codex-design.md`)
  están hechos. C (extensión de pi) sigue pendiente, sin fecha. Los demás
  hooks `.sh` migrarán a `exo hook` en iteraciones posteriores con el mismo
  patrón.

#### 4.3.1 Codex

El mismo comando sirve a Codex: `plugins/exo/hooks/codex.json` (referenciado
desde `plugins/exo/.codex-plugin/plugin.json`) cablea `SessionStart`,
`UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostCompact` y `Stop` como
`exo hook codex <evento>`; la entrada de `SessionStart` lleva `--min` y las
demás `|| exit 0`. Los matchers usan los nombres reales de las tools
(`Bash`, `apply_patch`, `collaborationspawn_agent`/`spawn_agent`): el alias
`Agent` no casa el spawn en 0.166.0.

Lo que cambia respecto a Claude, todo medido contra Codex 0.166.0:

- **Nadie más inyecta las reglas duras** (en Claude lo hace el mod). En el
  `SessionStart` el orden es contrato (1.500 B) → reglas → reafirmación y
  avisos, con lo prescindible **al final** porque Codex trunca por el medio un
  `additionalContext` de más de 2.500 tokens (`additionalContextLimit`).
- **`PostCompact` no puede emitir contexto.** Escribe una marca en el journal y
  el siguiente `UserPromptSubmit` inyecta reglas + reafirmación una sola vez
  (o antes, el `SessionStart` con `source=compact`, que Codex 0.166.0 sí emite).
- **`systemMessage` no se ve en `codex exec`**; por eso un `Avisa` va también
  como contexto.
- **Verify degradado:** `PostToolUse` de Bash trae el comando pero no `exit_code`, así que
  verify queda en solo log (`ok: null`).

Matriz guard × harness (la fuente es `engine/src/hook/matriz.rs`; un test exige
que cada celda sea una decisión explícita):

| Guard | Claude | Codex |
|---|---|---|
| git -C, zero-residuo (`git add -A`), search-first, index, contrato, gate pendiente | Soportado | Soportado |
| Verify | Soportado | Degradado (solo log) |
| secretos | Soportado | Soportado (`Bash` y `apply_patch`) |
| estado-compartido (`git stash`, `reset --hard`…) | Soportado (`ask`) | Degradado (Codex no admite `ask`: aviso al modelo) |
| regla-cuando (reglas con `cuando:`) | Soportado | Soportado (`Bash`, `apply_patch` y `spawn_agent`) |
| Recall tras `compact` | Soportado | Soportado |
| Detección de superpowers, testigo `ss-<sid>` | Soportado | No soportado (leen `~/.claude/`) |
| Inyección de reglas, marca post-compact | No soportado (lo hace el mod) | Soportado |
| captura, captura-arranque, marca-kb | Soportado | Soportado |
| captura-cierre (`SessionEnd`) | Documentado (activo; el golden 2.1.317 no trae el evento) | No soportado (no emite `SessionEnd`: promueve la ociosidad) |

**Instalación.** Los pasos de usuario están en `docs/instalacion.md` §5.1:
`exo setup codex` registra los roles `exo-consultor` y `exo-executor`
(`~/.exo/codex-agents/`) en un bloque `# >>> exo` / `# <<< exo` de
`$CODEX_HOME/config.toml`, editado como texto para no reordenar lo del usuario.
Los hooks corren con el `PATH` de la sesión de Codex: lanzado desde un IDE con
un `PATH` mínimo no encuentra `exo`, y el `--min` de `SessionStart` lo hace
notar. `scripts/smoke-codex.sh --real` verifica el plugin instalado de extremo
a extremo (a mano, con la cuenta del dueño; no es CI). Trae su propia KB
temporal (sembrada con `exo init` e indexada, con una ficha del repo del smoke
y una regla global), así que no depende de la KB del dueño; con `--seco`
prepara todo y comprueba solo que `SessionStart` trae contrato y reglas, sin
lanzar `codex`. Corre también en Windows (shim `.cmd`, `USERPROFILE`;
`EXO_REAL_BIN` fija el binario). `scripts/smoke-claude.sh` es otra cosa: solo
recaptura el golden de payloads de hooks de Claude Code con hooks de volcado;
no ejercita `exo` y no tiene modo `--real`. Bajo `claude -p`, el paso `/compact` puede no
ejecutarse y dejar el golden sin `PreCompact` ni `SessionStart` con
`source=compact`.

### 4.4 Skills, agentes y scripts de `orchestrate`

**Skills.** Cada una es un `SKILL.md` router con reference files:
`brainstorm`, `factory`, `plan`, `orchestrate`, `tdd`, `debug`, `verify`,
`document`, `distill`, `sections`, `coordinate`, `audit`, `draft`, `close`. Cubren el ciclo completo de trabajo. Hay dos formas de
llegar a un plan: el flujo guiado (`brainstorm`: diálogo, spec y aprobación
del usuario) y la fábrica autónoma (`factory`, opt-in: prior art, divergente, plan con
`**Modo:** libre`, deductivo y evaluador, sin aprobaciones salvo borrar o
migrar datos, secretos, publicar fuera, gastar o reescribir historial
compartido). Tiene tres recorridos: carril pequeño, carril grande en prosa y
campaña con Workflow (`workflows/plan.js` y `workflows/build.js`, que exigen
la herramienta Workflow); `plan` y `orchestrate` leen esa marca. `document` y `distill` son las que
escriben en la KB (vía `exo write`). El catálogo destila
[`obra/superpowers`](https://github.com/obra/superpowers) (MIT) más doctrina
propia; el reparto exacto está en `plugins/exo/README.md`. La lista de skills
es la de `ls plugins/exo/skills`. `sections` parte un repo en secciones disjuntas y lanza
una fábrica por sección en paralelo. `coordinate` lleva una tanda de
issues repartida en sesiones (agrupar, lanzar, comprobar, ordenar merges) sin
programar, o lanzada en serie con `scripts/factory-dispatch.sh` (y sin lanzarla,
con el timer de `scripts/factory`). `audit` juzga en solo lectura lo que entregó una corrida autónoma,
contrastando el PR con su transcript. `draft` redacta un texto que otros van a
juzgar (memoria, candidatura, pitch) con redactores, experto y lector en frío
que debaten hasta firmar una versión; el orquestador no escribe prosa. `close` cierra la sesión a petición del
usuario: inventario, `document`, issues, limpieza de lo propio y archivar.

**Agentes** (`plugins/exo/agents/`):

- `exo:executor`: ejecutor de tareas de implementación acotadas, con la
  doctrina de buena ingeniería en su system prompt (verificar antes de
  declarar hecho, commits por rutas explícitas, cambios pequeños). Sin
  `Agent`: no delega.
- `exo:consultor`: consultor de solo lectura para decisiones de diseño y
  review adversarial de premisas. Devuelve recomendación, condición de
  invalidación medible y evidencia etiquetada; no edita nada. Se despacha con
  un brief salido de `plugins/exo/skills/brainstorm/consultor-brief.md`.

**Scripts de `orchestrate`** (`plugins/exo/skills/orchestrate/scripts/`):
`task-dag` calcula las olas de ejecución de un plan (tareas con `Files`
disjuntos y sin dependencia transitiva comparten ola) y con `--lint` comprueba
el contrato del plan (con `**Modo:** libre`, `## Prior art` y `## Aceptación`
en lugar de `**Spec:**`); `task-brief --adelanta` da el brief de una tarea
de una ola posterior que solo depende de una interfaz, para construirla en
paralelo (solo en planes libres); `task-brief` extrae el
texto de una tarea a un fichero que el ejecutor lee de una vez;
`review-package` genera el paquete de review (commits, stat y diff neto desde
el BASE registrado de la tarea, más tres secciones informativas: `## MUTACIÓN`
(apagada por defecto: es instrumento de eval y `EXO_MUTATION=1` la enciende),
`## TESTS` con la proporción test:producción y, con la mutación encendida y por
encima de 3:1 y 150 líneas de test, el delta-kill (la mutación con los tests del
diff en su estado de BASE; delta 0 = candidato `delete-test`), y `## NORMATIVOS` con las líneas normativas que el
diff añade y borra, que el reviewer adjudica una a una); `red-witness` corre un comando, imprime la línea testigo
`exo-red-witness exit=N` al final de stderr (el journal de `exo hook` la anota
con el `agent_id` y `red-gate.sh` la busca por agente) y deja además su RED
en `.superpowers/sdd/red.log` como evidencia legible, que el gate ya no lee
(#271: solo crecía y era del repo, no del agente);
`sdd-workspace` resuelve el directorio de trabajo de un plan (y `wave-close`
corre los comandos de `## Cierre de ola` del ledger o, si no los trae, del plan); `rulings-collect`
recoge los `Ruling:` del ledger para el cierre.

### 4.5 Compatibilidad binario↔plugin

`plugins/exo/ENGINE_MIN` declara el engine mínimo que el plugin necesita (hoy
`0.19.0`). Se vigila en dos sitios: la entrada de `SessionStart` de los dos
harness es `exo hook <h> SessionStart --min <ENGINE_MIN>` (`scripts/test-versiones.sh`
exige que coincida con `ENGINE_MIN`), y `exo doctor` lo compara en el check
`plugin_compat`. Un engine que no conoce `--min` falla en clap con rc=2, que
el harness registra como error una vez por sesión; uno que lo conoce pero es más
viejo devuelve un aviso y el fallback embebido (en Codex, «sin reglas duras»).
Ningún otro hook lo comprueba (sería un spawn de `exo --version` por disparo).
La regla: se sube en el mismo PR en que un skill
o script pasa a depender de un comportamiento nuevo del engine; ver el límite
en §7.

## 5. El contrato de la KB

Definido por la semilla `engine/kb-template/` (que `exo init` vuelca) y por el
código que la lee (`nota.rs`, `walker.rs`, `recall.rs`, `reglas.rs`).

**Estructura de directorios:**

```
kb/
├── core/        # doctrina e identidad estables; punto de entrada (core-index.md es el mapa)
├── projects/    # una nota por proyecto: el destilado canónico, "la foto, no el vídeo"
├── learnings/   # principios reutilizables, independientes del proyecto que los originó
├── log/         # bitácoras cronológicas append-only, una por proyecto
├── archive/     # retirado de circulación activa (SÍ se indexa)
├── AGENTS.md    # el contrato de lectura/escritura para agentes
└── README.md
```

**Frontmatter.** Lo que el parser (`nota::parsea_nota`, deserialización laxa:
claves de más no rompen) y `exo rules` consumen:

```yaml
---
permalink: "mi-kb/core/core-index"   # OBLIGATORIO para indexarse; el indexer jamás lo genera
title: core-index — mapa de esta KB  # opcional (cae al nombre del fichero)
type: note                            # opcional
tier: stable                          # stable | log | core (core marca las notas de arranque; §3.6)
tags: [core, indice]                  # tolerado, no lo consume el engine
slug: mi-repo                         # solo exo rules: nombre del repo al que aplica la nota
repos: [owner/mi-repo]                # solo exo rules: repos a los que aplica (último segmento)
---
```

- `permalink` es la identidad: `<nombre-kb>/<carpeta>/<slug>`. El slug pliega
  diacríticos y colapsa a guiones (no es invertible, por eso el índice guarda
  también `ruta`).
- `tier` gobierna la escritura y el presupuesto: `stable` se edita como delta
  (append rechazado por `exo write`), `log` crece por append, `core` marca las
  notas de arranque. Los techos de bytes están en §3.8. La regla de oro del
  contrato (`AGENTS.md`): *canon como delta, bitácora como append, nota nueva
  casi nunca*; y en las notas con presupuesto, retirar entradas muertas, no
  comprimir las vivas.
- Los **wikilinks** `[[destino]]` / `[[destino|alias]]` del cuerpo alimentan
  el grafo `aristas`; un link a nota inexistente queda con destino NULL y se
  cura solo cuando la nota aparece. El lint lo reporta como `broken_link`.
- **Reglas duras.** Una nota de proyecto (y `core/reglas-duras.md` para las
  globales) puede llevar una sección `## Reglas duras` con bullets `- `,
  máximo 10 (§4.2). Se gatea con `exo rules --check` y el pre-commit.

La semilla cumple el contrato de arranque que los hooks esperan de una KB: su
`core-index` es `tier: core` (lo que `exo recall` selecciona en modo
arranque), contiene la sección `## Contrato de memoria` que `exo hook`
(`SessionStart`) valida y extrae, y las secciones `## Doctrina compacta` y `## Cores` que lee
`compose-inject.sh`; `AGENTS.md` documenta el tier `core` y las reglas
globales. Siembra también `core/reglas-duras.md` vacío (opcional) y
`projects/_template.md` con `repos:` y `## Reglas duras`. Una KB recién creada con `exo init` arranca, por tanto, con su
propio mapa, no con el fallback embebido. Lo que `exo init` no siembra es el
pre-commit: se instala aparte (§3.8).

## 6. Evals

`evals/` no es una suite de CI: es el **registro de gates pre-registrados**
con los que se decidió cada pieza. El gate se redacta y commitea antes de la
corrida, y los números no se renegocian. Estado: **gate** = decidió algo con
umbral pre-registrado; **orientativo** = sin pre-registro, para comparar
palancas; **histórico** = mide algo que ya no existe.

| Carpeta | Qué mide | Estado | Verdict |
|---|---|---|---|
| `evals/retrieval-fase0/` | Línea base de 55 queries sobre la KB real; su gate decidió que el engine fuera Rust (la semántica local resultó load-bearing). Contiene el sweep de calibración de la fusión | gate, cerrado | `evals/retrieval-fase0/verdict/m0-verdict.md` |
| `evals/e1-read/` | Cierre de la capa de lectura: paridad de corpus, retrieval pareado contra basic-memory y latencia | gate, cerrado | `evals/e1-read/verdict/` |
| `evals/retrieval-heldout/` | Held-out de 92 queries nuevas (campaña C), ya **consumido**: cualquier cambio de fusión, umbral o troceado exige un gold nuevo. El gold J (dos jueces LLM ciegos, κ ≥ 0,6 pre-registrado) es ese gold nuevo; vive fuera del repo, aquí están el método y el harness | gate, cerrado | `evals/retrieval-heldout/verdict/c-verdict.md`, `evals/retrieval-heldout/verdict/gold-j-acuerdo.md` |
| `evals/b-retrieval/` | `rapido.py` corre `exo search` por brazo y da hit@5 y MRR@10 por estrato contra el gold J; `fusion.py` simula operadores de fusión offline. Con ellos se decidieron FTS en OR y CombSUM | orientativo | sin verdict: los scripts son el instrumento |
| `evals/prep-m3/` | Paridad de **movimientos** de las skills destiladas frente a sus fuentes de superpowers, con checklists gold por skill y un revisor fresco | gate, cerrado | `evals/prep-m3/verdict/` |
| `evals/ablacion-k/` | Ablación del recall inyectado por prompt: motivó borrar ese hook | gate, cerrado | `evals/ablacion-k/verdict-etapa1.md` |
| `evals/recall-coste/` | Latencia (`hook_ms`, p95) de los hooks de recall por prompt, campañas A e I. Mide un hook que ya no existe | histórico | `evals/recall-coste/verdict/2026-09-campana-a.md` |
| `evals/techo-reglas/`, `techo-reglas-2/`, `techo-reglas-3/`, `techo-reglas-3b/` | Techo y dilución de las reglas duras: de dónde sale el canal de system prompt (el `additionalContext` no pasó el gate, el system prompt sí), el máximo de 10 y las globales mecánicas | gate, cerrados | `evals/techo-reglas/verdict.md`, `evals/techo-reglas-2/verdict.md`, `evals/techo-reglas-3/verdict.md`, `evals/techo-reglas-3b/verdict.md` |
| `evals/ap/` | Que la selección de reglas de proyecto no diluya frente a una regla sola | gate, pasa | `evals/ap/verdict.md` |
| `evals/rubrica-reglas/` | Validación de la rúbrica que decide qué regla sale cuando entra una nueva (`document/routing.md`) | gate, cerrado | `evals/rubrica-reglas/verdict.md` |
| `evals/campana-m/` | Memoria entre sesiones: si más memoria (X, N) mueve algo frente a una memoria mínima. Veredicto: memoria mínima | gate, cerrado | `evals/campana-m/verdict.md` |
| `evals/uso-real/` | Medición en sesiones reales; de ahí sale el backtest del detector de `delegar-decision.sh` | gate, cerrado | `evals/uso-real/verdict.md` |
| `evals/pipeline-a-plus/` | Línea base de mutation score del pipeline de calidad de código | orientativo | `evals/pipeline-a-plus/linea-base-2-verdict.md` |

Un límite declarado: el fichero de queries (`eval.jsonl`, referenciado por el
harness), el gold J y la KB contra la que se midió **no están en el repo**: son
privados. Los evals publicados son audit trail verificable de método y
resultados, no un benchmark reproducible por un tercero tal cual.

## 7. Límites conocidos

Solo lo abierto; el detalle y el siguiente paso de cada uno viven en
`docs/backlog.md`.

- **`ENGINE_MIN` solo se comprueba en `SessionStart`.** Vale `0.19.0`, que
  cubre todo lo que el plugin invoca (`exo secrets` y el gate de secretos de
  `write`, 0.19; el adapter de Codex y `--min` desde 0.15,
  `exo hook` desde 0.14, `rules --coverage` 0.13, `repos:` 0.12,
  `lint --baseline` 0.11, `rules` global y `--check` 0.10). Un `exo` que no
  conoce `--min` falla ruidosamente en ese evento (clap, rc=2); uno que lo
  conoce y es más viejo avisa. Pero los demás eventos llevan `|| exit 0`, así
  que un binario viejo en el `PATH` deja los guards sin efecto sin más señal
  que esa del arranque, y las rutas
  de scripts que dependen de funciones posteriores degradan con aviso
  (`cobertura-reglas.sh`, `kb-precommit.sh`). Regla: se sube en el mismo PR en
  que un skill o script pasa a depender de un comportamiento nuevo; ya se
  olvidó dos veces. La release del engine se publica antes que el plugin que
  sube `ENGINE_MIN`.
- **El desfase binario↔plugin solo se vigila en dos sitios** (`exo doctor` y
  `--min` de `SessionStart`, §4.5).
- **`red-gate.sh` es solo log.** La promoción a deny (marker por `agent_id`, la
  segunda llamada pasa) espera a ≥10 executors con falsos positivos ≤20 %
  medidos en el reflex-log. Hasta 1.35.0 la medida no valía: el gate leía un
  `red.log` del repo que solo crecía, y un RED viejo aprobaba a todos los
  executors (#271). Cuentan los `red-gate`/`red-gate-ok` desde el engine 0.17.0.
- **El doble bloqueo de `delegar-decision.sh` y `sdd-wake-guard.sh` en
  interactivo** solo está verificado de extremo a extremo en `claude -p`.
- **Cobertura de reglas por repo.** Un repo sin nota, o con nota sin sección
  `## Reglas duras`, vuelve al default sin que nadie lo vea en la sesión. Lo
  detectan `exo doctor` (check `rules_coverage`: `warn` informativo, nunca
  `fail`, para fichas sin `slug`/`repos:` o sin la sección) y
  `cobertura-reglas.sh` en `/distill`. Una nota que no es ficha de un repo se
  marca `anexo: true` y queda fuera. Un repo sin ninguna ficha sigue sin verse.
- **Dilución de reglas de proceso.** Una regla que pide un cambio de conducta
  caro (p. ej. «lanza un agente») se pierde cuando hay otras reglas en el
  system prompt; las reglas mecánicas no (`evals/techo-reglas-3b/verdict.md`).
  Es una tarea con k=3: indica dirección, no efecto general.
- **La suite de tests del engine no es hermética fuera de la máquina de
  desarrollo**: los tests que embeben texto dependen del cache local del
  modelo ONNX (~0,6 GB); el gate de hermeticidad
  (`engine/scripts/test-hermetico.sh`) cubre la config pero no esa segunda
  dependencia.
- **Troceado y fusión son la calibración de un corpus concreto**: 900 chars,
  β=0.6, bonus=0.0 y el umbral 0.40 son los ganadores del sweep sobre la KB
  del autor; no hay mecanismo de recalibración para otra KB.
- **El `cap ~700 B` de `estilo-directo.sh` no lo impone nadie**: el script
  inyecta el `.md` entero (hoy 509 B).

## Dónde está la historia

Este documento no cuenta cómo se llegó aquí. Los porqués y los cambios fechados
están en `docs/backlog.md` (ledger de frentes abiertos y cerrados, con sus
identificadores de campaña y decisión), en las specs y planes de
`docs/superpowers/`, en los verdicts de `evals/` (§6) y en el log de git
(`git log -- engine/ plugins/exo/`).
