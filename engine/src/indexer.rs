use crate::abre_db;
use crate::aristas::{reindexa_aristas_de_nota, resuelve_destinos};
use crate::con_embedder_de_proceso;
use crate::config_embeddings;
use crate::nota::parsea_nota;
use crate::schema::crea_schema;
use crate::trozos::trocea;
use crate::vectores;
use crate::walker::walk_kb;
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::time::UNIX_EPOCH;

/// Recencia de `ruta_rel` (relativa a `kb`) según el último commit de git
/// que la tocó — JAMÁS mtime (§6.2 regla 2: ningún `created:` en frontmatter,
/// un clone fresco resetea mtimes). `None` si el fichero no tiene commits
/// (nuevo, aún no versionado) o si `git` falla por cualquier motivo — la
/// columna `notas.git_epoch` admite NULL para este caso, no es un error de
/// indexado.
///
/// Este es el idioma git **fail-silent**. Si necesitas el idioma
/// **fail-loud** (un fallo de git aborta en vez de degradar), usa
/// `gitx::ultimo_commit` — así lo hace `objetivos::busca_objetivos`.
pub fn git_epoch_de(kb: &Path, ruta_rel: &Path) -> Option<i64> {
    let salida = Command::new("git")
        .arg("-C")
        .arg(kb)
        .arg("log")
        .arg("-1")
        .arg("--format=%ct")
        .arg("--")
        .arg(ruta_rel)
        .output()
        .ok()?;

    if !salida.status.success() {
        return None;
    }

    let texto = String::from_utf8(salida.stdout).ok()?;
    let texto = texto.trim();
    if texto.is_empty() {
        return None;
    }
    texto.parse::<i64>().ok()
}

/// Resultado de una corrida de `indexa` (base del `data` del envelope de
/// `index`/`rebuild`, spec §4).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Resumen {
    #[serde(rename = "indexed")]
    pub indexadas: usize,
    #[serde(rename = "skipped")]
    pub saltadas: usize,
    /// Notas vistas por el walk cuyo frontmatter no dio un `permalink`
    /// legible (YAML roto, o `permalink` ausente) — `parsea_nota` las
    /// devuelve `None` y el bucle de `indexa` hacía `continue` sin sumar a
    /// NINGÚN contador (C2, review de rama): invisibles en el envelope, así
    /// que un `exo init` que vuelca 18 ficheros e indexa 0 salía exit 0. Este
    /// contador es justo lo que faltaba para que ese hueco fuera
    /// representable.
    #[serde(rename = "unreadable")]
    pub sin_permalink: usize,
    #[serde(rename = "deleted")]
    pub borradas: usize,
    /// Trozos que pasaron por el modelo en esta corrida (M6-01b). Campo
    /// aditivo del envelope: no sube `SCHEMA_VERSION` (envelope.rs).
    #[serde(rename = "chunks_embedded")]
    pub trozos_embebidos: usize,
    /// Trozos cuyo texto no cambió y reutilizaron su embedding almacenado.
    /// Es la métrica que dice si el cache está sirviendo de algo.
    #[serde(rename = "chunks_reused")]
    pub trozos_reusados: usize,
}

/// Pipeline de `exo index`/`exo rebuild` (spec §3): walk de `kb` → por nota,
/// skip si `mtime` no cambió o reparse+reindex completo si cambió → borrado
/// de las notas cuya `ruta` ya no aparece en el walk. `git_epoch` se refresca
/// en cada reindex (regla 2: la recencia consumida por ranking/recall es
/// `git_epoch`, `mtime` es SOLO detección de cambio).
///
/// `aristas` se puebla desde los `[[wikilinks]]` del cuerpo de cada nota
/// (M2-04); `trozos`/`vectores` se pueblan aquí (M2-06): cada nota
/// (re)indexada se trocea (`trozos::trocea`, spec §2.1) y sus trozos se
/// embeben en batch, con `vectores.rowid = trozos.id` (§2). El embedder de
/// fastembed se inicializa perezosamente y una única vez por PROCESO
/// (`con_embedder_de_proceso`, no una variable local a esta función) para
/// que un `exo index` sin cambios no pague la carga del modelo (§3,
/// coherente con el skip por mtime).
pub fn indexa(kb: &Path, db_ruta: &Path) -> Result<Resumen> {
    let conn = abre_db(db_ruta)?;
    crea_schema(&conn)?;

    // Guarda de modelo (Ola 1 T1), primero de todo y ANTES de tocar
    // fastembed: aborta rápido y sin cargar el modelo si la config cambió
    // desde la última corrida. `cfg.modelo`/`cfg.dims` se reutilizan un poco
    // más abajo para el upsert de meta (junto a `kb_root`), así que se leen
    // una única vez aquí.
    // Deuda conocida (Ola 1 T1): esta lectura es incondicional desde que esta
    // guarda existe. Antes, la config solo se leía perezosamente al construir
    // el `Embedder`, así que un `exo index` sin nada que indexar funcionaba
    // sin config. Sigue sin funcionar sin ella: un `exo index` sin trabajo
    // falla igual si el fichero no existe. Lo que cambió en Ola 1A T3 es de
    // dónde sale ese fichero — ya no es el de otro producto, sino
    // `~/.exo/config.toml` propio, y el error es accionable porque nombra
    // `exo init` (Task 4) como la forma de crearlo.
    let cfg = config_embeddings().context("leer config de embeddings")?;
    verifica_modelo(&conn, &cfg.modelo)?;

    // meta.kb_root: procedencia del índice (M6-04 §2.1). Se escribe en cada
    // corrida por upsert — si la KB se mueve, el índice siguiente lo refleja.
    // Canónica y absoluta: kbx la usa como raíz para abrir ficheros, y una
    // ruta relativa dependería del cwd del proceso que llame a kbx.
    let kb_abs = std::fs::canonicalize(kb)
        .with_context(|| format!("canonicalizar raíz de KB {}", kb.display()))?;
    comprueba_kb_root(&conn, &kb_abs, OrigenComprobacion::IndexORebuild)?;
    conn.execute(
        "INSERT INTO meta (clave, valor) VALUES ('kb_root', ?1)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![kb_abs.to_string_lossy()],
    )
    .context("escribir meta.kb_root")?;

    // meta.modelo_embeddings/meta.dims_embeddings: se escriben aquí, junto a
    // kb_root, y NO al final de la función. La clave no describe "la última
    // indexación terminó bien": describe de qué modelo son los vectores que
    // hay en esta DB. Y como el bucle de abajo commitea por nota
    // (`tx.commit()`, transacción por nota), esa procedencia es un hecho
    // desde la PRIMERA nota commiteada, no desde que la corrida entera
    // termina. Si el upsert viviera al final y la corrida abortara a mitad
    // (panic, OOM, `kill -9`, disco lleno), las notas ya commiteadas
    // quedarían en disco con vectores del modelo actual mientras la clave
    // seguiría ausente o con el modelo previo; la corrida siguiente, con la
    // config ya cambiada a otro modelo, leería esa ausencia como "índice
    // viejo, migración silenciosa" (rama `None` de `verifica_modelo`) y
    // mezclaría vectores de ambos modelos bajo la propia guarda que existe
    // para impedirlo. Escribiendo la clave antes de embeber nada, un abort a
    // mitad deja `meta` ya apuntando al modelo de esta corrida, y la corrida
    // siguiente con otra config choca contra la guarda y aborta antes de
    // mezclar.
    conn.execute(
        "INSERT INTO meta (clave, valor) VALUES ('modelo_embeddings', ?1)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![cfg.modelo],
    )
    .context("escribir meta.modelo_embeddings")?;
    conn.execute(
        "INSERT INTO meta (clave, valor) VALUES ('dims_embeddings', ?1)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![cfg.dims.to_string()],
    )
    .context("escribir meta.dims_embeddings")?;

    let rutas_absolutas = walk_kb(kb)?;

    // Antes de comparar nada: las filas escritas por una versión anterior
    // llevan el separador nativo, y la comparación es por cadena exacta.
    migra_rutas_portables(&conn)?;

    // Ola 1 G Task 3 (backlog:524-566): un `git log` para TODA la KB en vez
    // de uno por nota. `None` hasta que la primera nota REALMENTE necesita un
    // `git_epoch` (se puebla más abajo con `get_or_insert_with`, dentro del
    // bucle) — perezoso a propósito, no un detalle de estilo: un `exo index`
    // sin cambios (todas las notas `saltadas`, el escenario `s3` del bench de
    // la Task 1) nunca llega a la línea que consulta `git_epoch`, y antes de
    // esta guarda eso significaba CERO procesos git. Calcular el lote
    // incondicionalmente aquí arriba —como hacía la primera versión de esta
    // task— cambiaba ese caso de 0 procesos a 1 (el `git log --name-only`
    // sobre el historial completo, aunque su resultado nunca se llegara a
    // consultar): una regresión medible en el caso más común, justo el que
    // Task 1 instrumentó (medido el 2026-09-15, ver report). `unwrap_or_default()`
    // en el `get_or_insert_with` degrada a mapa vacío si `kb` no es repo git o
    // `git log` falla — mismo resultado final que antes (fallback per-nota
    // para cada ruta, `git_epoch_de` ya es fail-silent).
    let mut epochs_batch: Option<HashMap<String, i64>> = None;

    // Notas con trozos sin vector: las dejó un índice solo de texto. Con los
    // embeddings activos hay que rehacerlas aunque su mtime no haya cambiado.
    let sin_vectores: HashSet<String> = if cfg.activos {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT n.ruta FROM trozos t JOIN notas n ON n.permalink = t.permalink
             WHERE t.id NOT IN (SELECT rowid FROM vectores)",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()
            .context("listar notas sin vectores")?
    } else {
        HashSet::new()
    };

    let existentes: HashMap<String, f64> = {
        let mut stmt = conn.prepare("SELECT ruta, mtime FROM notas")?;
        stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };

    let mut indexadas = 0usize;
    let mut saltadas = 0usize;
    let mut sin_permalink = 0usize;
    let mut trozos_embebidos = 0usize;
    let mut trozos_reusados = 0usize;
    let mut vistas: HashSet<String> = HashSet::new();

    for ruta_abs in &rutas_absolutas {
        let ruta_rel = ruta_relativa(kb, ruta_abs)?;
        vistas.insert(ruta_rel.clone());

        let mtime = mtime_de(ruta_abs)?;
        if existentes.get(&ruta_rel) == Some(&mtime) && !sin_vectores.contains(&ruta_rel) {
            saltadas += 1;
            continue;
        }

        let Some(n) = parsea_nota(ruta_abs)? else {
            if crate::nota::frontmatter_yaml_invalido(ruta_abs) {
                eprintln!(
                    "aviso: {} frontmatter YAML inválido, se salta (no es un permalink ausente: corrige el YAML)",
                    ruta_abs.display()
                );
            } else {
                eprintln!(
                    "aviso: {} sin permalink en frontmatter, se salta (§6.2 regla 1)",
                    ruta_abs.display()
                );
            }
            sin_permalink += 1;
            continue;
        };

        // El lote se calcula aquí, la primera vez que una nota de VERDAD lo
        // necesita (`get_or_insert_with`, memoizado para el resto de esta
        // corrida de `indexa`) — nunca antes del bucle (ver el comentario de
        // más arriba). Solo si la ruta no aparece en el lote (nunca
        // commiteada, o el lote degradó a vacío) se paga el spawn per-nota de
        // `git_epoch_de`.
        let mapa_epochs = epochs_batch.get_or_insert_with(|| {
            crate::gitx::epochs_de_todo_el_historial(kb).unwrap_or_default()
        });
        let git_epoch = mapa_epochs
            .get(&ruta_rel)
            .copied()
            .or_else(|| git_epoch_de(kb, Path::new(&ruta_rel)));

        // Transacción por nota (M6, hallazgo del gate): sin esto, el upsert
        // de `notas` (mtime fresco) quedaba commiteado ANTES de embeber los
        // trozos. Un fallo a mitad (embed, lock, kill) dejaba la nota con
        // mtime nuevo y vectores viejos/ausentes, y la corrida siguiente la
        // saltaba para siempre (`existentes.get(&ruta_rel) == Some(&mtime)`
        // arriba). `unchecked_transaction` no exige `&mut Connection` (aquí
        // `conn` es inmutable) y hace rollback en `Drop` si no se commitea,
        // que es justo lo que queremos ante el `?` de cualquier paso
        // intermedio. `Transaction` derefa a `Connection`: las funciones que
        // reciben `&Connection` aceptan `&tx` sin cambios de firma.
        let tx = conn.unchecked_transaction()?;

        tx.execute(
            "INSERT INTO notas (permalink, ruta, titulo, tipo, mtime, git_epoch)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(permalink) DO UPDATE SET
               ruta = excluded.ruta, titulo = excluded.titulo, tipo = excluded.tipo,
               mtime = excluded.mtime, git_epoch = excluded.git_epoch",
            params![n.permalink, ruta_rel, n.titulo, n.tipo, mtime, git_epoch],
        )
        .with_context(|| format!("upsert de notas para {}", n.permalink))?;

        tx.execute(
            "DELETE FROM notas_fts WHERE permalink = ?1",
            params![n.permalink],
        )
        .with_context(|| format!("limpiar notas_fts previo de {}", n.permalink))?;
        tx.execute(
            "INSERT INTO notas_fts (titulo, cuerpo, permalink) VALUES (?1, ?2, ?3)",
            params![n.titulo, n.cuerpo, n.permalink],
        )
        .with_context(|| format!("insertar notas_fts de {}", n.permalink))?;

        reindexa_aristas_de_nota(&tx, &n.permalink, &n.cuerpo)
            .with_context(|| format!("reindexar aristas de {}", n.permalink))?;

        let (embebidos, reusados) =
            reindexa_trozos_de_nota(&tx, &n.permalink, &n.cuerpo, cfg.activos)
                .with_context(|| format!("reindexar trozos/vectores de {}", n.permalink))?;
        trozos_embebidos += embebidos;
        trozos_reusados += reusados;

        tx.commit()
            .with_context(|| format!("commit de la nota {}", n.permalink))?;

        indexadas += 1;
    }

    let mut borradas = 0usize;
    for ruta_rel in existentes.keys().filter(|r| !vistas.contains(*r)) {
        let permalinks: Vec<String> = {
            let mut stmt = conn.prepare("SELECT permalink FROM notas WHERE ruta = ?1")?;
            stmt.query_map(params![ruta_rel], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        for permalink in permalinks {
            conn.execute(
                "DELETE FROM notas_fts WHERE permalink = ?1",
                params![permalink],
            )?;
            conn.execute("DELETE FROM aristas WHERE origen = ?1", params![permalink])?;
            borra_trozos_y_vectores_de_nota(&conn, &permalink)
                .with_context(|| format!("borrar trozos/vectores de {permalink}"))?;
            conn.execute("DELETE FROM notas WHERE permalink = ?1", params![permalink])?;
            borradas += 1;
        }
    }

    // Pase final sobre TODA la tabla `aristas` (§diseño M2-04 punto 2): barato
    // sobre las ~115 notas de la KB, y hace que un link roto se cure solo en
    // cuanto la nota destino aparezca en un index/rebuild posterior.
    resuelve_destinos(&conn).context("resolver destino_permalink de aristas")?;

    Ok(Resumen {
        indexadas,
        saltadas,
        sin_permalink,
        borradas,
        trozos_embebidos,
        trozos_reusados,
    })
}

/// Borra los `trozos` de `permalink` y sus `vectores` correspondientes
/// (`vectores.rowid = trozos.id`, §2). Usado tanto al reindexar una nota
/// cambiada (reparse ⇒ reindex completo, spec §3 paso 2) como al borrar una
/// nota cuya `ruta` ya no aparece en el walk (deferred del gate m2-03 que
/// se ejecuta aquí: la cascada de m2-03 solo llegaba a `trozos`).
fn borra_trozos_y_vectores_de_nota(conn: &Connection, permalink: &str) -> Result<()> {
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare("SELECT id FROM trozos WHERE permalink = ?1")?;
        stmt.query_map(params![permalink], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for id in ids {
        vectores::borra(conn, id).with_context(|| format!("borrar vector rowid={id}"))?;
    }
    conn.execute(
        "DELETE FROM trozos WHERE permalink = ?1",
        params![permalink],
    )
    .with_context(|| format!("borrar trozos de {permalink}"))?;
    Ok(())
}

/// Reindexa `trozos`+`vectores` de una nota: borra lo previo (idempotente
/// ante re-ejecución), trocea `cuerpo` (spec §2.1) y embebe en batch. Nota
/// sin trozos (cuerpo vacío) jamás toca el embedder de proceso — ni lo
/// inicializa si aún no lo estaba (Task 2 del brief: "solo si hay algo que
/// embeber"). Con `embeber = false` los trozos sin vector previo se guardan
/// sin él; los que ya lo tenían lo conservan.
fn reindexa_trozos_de_nota(
    conn: &Connection,
    permalink: &str,
    cuerpo: &str,
    embeber: bool,
) -> Result<(usize, usize)> {
    // Cache de embeddings por CONTENIDO del trozo (M6-01b): se leen los
    // vectores previos ANTES de borrarlos, indexados por su texto. Un trozo
    // cuyo texto no cambió reutiliza su vector en vez de volver a pasar por
    // el modelo — patrón estándar (LlamaIndex guarda un hash por nodo en su
    // docstore y solo re-procesa lo que cambió). Medido en esta máquina:
    // ~1 s de carga del runtime + ~0,25 s por trozo, así que editar una
    // línea de una nota de 9 trozos pasa de 3,4 s a ~1,3 s; y una nota
    // reindexada por un cambio de frontmatter no paga NADA.
    //
    // La clave es el texto exacto, no la posición: insertar un párrafo al
    // principio desplaza todos los `orden` pero conserva los textos, así que
    // el cache sigue acertando donde un cache por (permalink, orden) fallaría
    // entero.
    let previos = embeddings_por_texto(conn, permalink)?;

    borra_trozos_y_vectores_de_nota(conn, permalink)?;

    let textos = trocea(cuerpo);
    if textos.is_empty() {
        return Ok((0, 0));
    }

    let pendientes: Vec<String> = {
        let mut vistos = HashSet::new();
        textos
            .iter()
            .filter(|t| !previos.contains_key(*t))
            .filter(|t| vistos.insert((*t).clone())) // un texto repetido se embebe una vez
            .cloned()
            .collect()
    };

    let recien_embebidos: HashMap<String, Vec<f32>> = if pendientes.is_empty() || !embeber {
        // Ni una llamada al embedder: ni siquiera se inicializa el modelo si
        // no lo estaba (la propiedad de m2-06 se conserva).
        HashMap::new()
    } else {
        let vectores_nuevos =
            con_embedder_de_proceso(|embedder| embedder.embebe_batch(&pendientes)).with_context(
                || format!("embed batch de {} trozos de {permalink}", pendientes.len()),
            )?;
        pendientes.iter().cloned().zip(vectores_nuevos).collect()
    };

    let mut embebidos = 0usize;
    let mut reusados = 0usize;

    for (orden, texto) in textos.iter().enumerate() {
        let vector = match previos.get(texto) {
            Some(v) => {
                reusados += 1;
                Some(v)
            }
            None if !embeber => None,
            None => {
                embebidos += 1;
                Some(recien_embebidos.get(texto).with_context(|| {
                    format!("embedding ausente del trozo {orden} de {permalink}")
                })?)
            }
        };
        conn.execute(
            "INSERT INTO trozos (permalink, orden, texto) VALUES (?1, ?2, ?3)",
            params![permalink, orden as i64, texto],
        )
        .with_context(|| format!("insertar trozo {orden} de {permalink}"))?;
        let id = conn.last_insert_rowid();
        if let Some(v) = vector {
            vectores::inserta(conn, id, v)
                .with_context(|| format!("insertar vector del trozo id={id}"))?;
        }
    }

    // `embebidos` cuenta trozos escritos con vector nuevo; si un mismo texto
    // se repite en la nota, el modelo lo vio una vez pero aquí suma varias.
    // Se prefiere así: la métrica responde "cuántos trozos NO se pudieron
    // reutilizar", que es la que interesa.
    Ok((embebidos, reusados))
}

/// Embeddings de los trozos actuales de `permalink`, indexados por su texto.
/// Se llama ANTES de borrar. Un trozo sin vector legible (blob corrupto,
/// fila ausente) simplemente no entra en el mapa: se re-embeberá, que es el
/// comportamiento seguro.
fn embeddings_por_texto(conn: &Connection, permalink: &str) -> Result<HashMap<String, Vec<f32>>> {
    let filas: Vec<(i64, String)> = {
        let mut stmt = conn.prepare("SELECT id, texto FROM trozos WHERE permalink = ?1")?;
        stmt.query_map(params![permalink], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()
            .with_context(|| format!("leer trozos previos de {permalink}"))?
    };

    let mut mapa = HashMap::with_capacity(filas.len());
    for (id, texto) in filas {
        if let Some(v) = vectores::lee(conn, id)? {
            mapa.insert(texto, v);
        }
    }
    Ok(mapa)
}

/// Aborta si el índice se construyó con un modelo de embeddings distinto al
/// que la config activa pide ahora. Sin esto, dos modelos de la misma
/// dimensión (768d: el jina actual y `multilingual-e5-base`) producen blobs
/// indistinguibles para `vectores::lee` — su `BYTES_ESPERADOS` filtra por
/// longitud, no por procedencia — así que un `exo index` incremental tras
/// cambiar el modelo mezclaría vectores de ambos en la misma tabla sin una
/// sola queja. `exo rebuild` no pasa por aquí con estado mixto: borra la DB
/// entera antes de indexar (`main.rs::corre`, `borra_antes`), así que la
/// clave no existe y esta guarda no tiene nada que comparar.
fn verifica_modelo(conn: &Connection, modelo_actual: &str) -> Result<()> {
    let previo: Option<String> = conn
        .query_row(
            "SELECT valor FROM meta WHERE clave = 'modelo_embeddings'",
            [],
            |r| r.get(0),
        )
        .optional()
        .context("leer meta.modelo_embeddings")?;

    match previo {
        // Índice viejo, de antes de esta guarda: no hay nada que comparar
        // todavía. Se deja pasar y el upsert del principio de `indexa`
        // (junto al de `kb_root`) escribe la clave por primera vez —
        // migración silenciosa hacia delante. Si ese índice viejo YA tenía
        // vectores (construidos con quién sabe qué modelo), la migración los
        // etiqueta como si fueran del modelo actual sin que nadie lo pida —
        // y como la clave queda escrita, la guarda de arriba (`Some(v) => `)
        // queda satisfecha para siempre: no hay corrida futura que vuelva a
        // detectarlo. `COUNT(*)` contra `vectores` (vec0) funciona igual que
        // sobre cualquier tabla normal (verificado, no asumido). Si hay
        // vectores, se avisa por stderr antes de dejar pasar — nunca por
        // stdout, que llevan los consumidores de `--json` — y sin bloquear:
        // sigue siendo `Ok`, la migración sigue siendo silenciosa en el
        // sentido de "no aborta", solo deja de serlo en el sentido de "nadie
        // se entera".
        None => {
            let n: i64 = conn
                .query_row("SELECT COUNT(*) FROM vectores", [], |r| r.get(0))
                .context("contar vectores para el aviso de migración silenciosa")?;
            if n > 0 {
                eprintln!(
                    "aviso: el índice traía {n} vectores sin modelo registrado; \
                     se etiquetan como {modelo_actual}. Si se construyeron con otro \
                     modelo, corre 'exo rebuild'."
                );
            }
            Ok(())
        }
        Some(v) if v == modelo_actual => Ok(()),
        Some(v) => bail!(
            "el índice se construyó con {v}, la config pide {modelo_actual}: corre 'exo rebuild'"
        ),
    }
}

/// Distingue el remedio que ofrece `comprueba_kb_root`: `index`/`rebuild`
/// tienen `--db`, `init` no (resuelve por `$EXO_DB`, `db_de_init` en
/// `inicia.rs`). Mismo guard, mensaje distinto por llamador — antes era un
/// único texto que recomendaba `--db` incluso disparado desde `init`
/// (docs/backlog.md, "la guarda 'una DB sirve a una KB' recomienda --db a
/// init, que no lo tiene").
#[derive(Clone, Copy)]
pub enum OrigenComprobacion {
    IndexORebuild,
    Init,
}

/// H1 (campaña A): una DB sirve a UNA KB. `meta.kb_root` es de un solo valor
/// y el walk borra toda ruta que no ve, así que indexar otra KB sobre la
/// misma DB borraba en silencio el índice de la primera (exit 0, medido el
/// 2026-09-13), o reventaba con `UNIQUE constraint failed: notas.ruta` si las
/// dos compartían rutas (dos KBs de `exo init`).
///
/// Pasa si no hay `kb_root`, si coincide con `kb_abs` (ambas canónicas) o si
/// la KB registrada ya no existe en disco: eso es una KB movida, y seguir
/// actualizando `kb_root` es el contrato de siempre.
pub fn comprueba_kb_root(
    conn: &Connection,
    kb_abs: &Path,
    origen: OrigenComprobacion,
) -> Result<()> {
    let Some(previo) = kb_root_conflicto(conn, kb_abs)? else {
        return Ok(());
    };
    let remedio = match origen {
        OrigenComprobacion::IndexORebuild => format!(
            "usa otra --db para esta, o `exo rebuild --kb {} --db <esta db>` \
             si de verdad quieres reemplazar el índice",
            kb_abs.display()
        ),
        OrigenComprobacion::Init => {
            "usa otro $EXO_DB para esta KB (`EXO_DB=<ruta> exo init …`), o borra/reemplaza \
             la DB actual si de verdad quieres reutilizarla"
                .to_string()
        }
    };
    bail!(
        "este índice es de otra KB que sigue en disco: {previo} (pediste {}). \
         Una DB sirve a UNA KB: {remedio}",
        kb_abs.display()
    )
}

/// Dato compartido de `comprueba_kb_root` (escritura, bail) y
/// `aviso_kb_root_lectura` (lectura, `search`/`recall`, no bail): lee
/// `meta.kb_root` y decide si hay un conflicto REAL contra `kb_abs` — existe,
/// es distinto, y la KB previa sigue siendo un directorio en disco (si ya no
/// existe, es una KB movida/renombrada y no cuenta como conflicto en ninguno
/// de los dos caminos). `kb_abs` debe llegar ya canonicalizada por el
/// llamador, igual en escritura que en lectura, para no comparar formas
/// distintas de la misma ruta.
fn kb_root_conflicto(conn: &Connection, kb_abs: &Path) -> Result<Option<String>> {
    let previo: Option<String> = conn
        .query_row("SELECT valor FROM meta WHERE clave = 'kb_root'", [], |r| {
            r.get(0)
        })
        .optional()
        .context("leer meta.kb_root")?;
    let Some(previo) = previo else {
        return Ok(None);
    };
    if previo == kb_abs.to_string_lossy() || !Path::new(&previo).is_dir() {
        return Ok(None);
    }
    Ok(Some(previo))
}

/// Aviso de LECTURA (agravante silencioso del guard H1 de escritura,
/// `comprueba_kb_root`): `search`/`recall` abren la DB que resuelva su
/// precedencia habitual y consultan directamente, sin comparar nunca
/// `meta.kb_root` contra la KB que se les pidió — así que una config cuyo
/// `[index] db` apunta al índice de OTRA KB (p.ej. el bug de `init` que
/// arregló esta misma rama, o una edición manual futura) respondía en
/// silencio con los resultados de la KB equivocada, exit 0.
///
/// **BEST-EFFORT TOTAL** (regla de diseño del review que añadió esta firma,
/// 2026-09-13): esto corre en el hook de CADA prompt (`exo recall`), así
/// que un fallo aquí JAMÁS puede cambiar el exit code ni los resultados
/// reales de `search`/`recall`. Por eso NO devuelve `Result`: `kb: None`
/// (comando sin KB resoluble, p.ej. `search --db` sin config) o cualquier
/// fallo interno se convierten en `None` sin excepción —
/// - `kb` no canonicaliza (no existe en disco: mismo criterio indulgente
///   que una KB movida, `kb_root_conflicto` ya lo trata igual);
/// - la query de `meta.kb_root` falla (DB de schema anterior a M6-04 sin
///   tabla `meta` — «no such table: meta» — o cualquier otro error de
///   SQLite): `kb_root_conflicto` propaga con `Context` para el camino de
///   ESCRITURA, y aquí ese `Result` se degrada con `.ok().flatten()`.
///
/// Se llama SIEMPRE sobre la conexión que el llamador YA tiene abierta
/// para su propia consulta (`busca`/`busca_vector` en `buscador.rs`,
/// `recall_arranque`/`recall_consulta` en `recall.rs`, vía `busca_hybrid`
/// para el arm vector): nunca abre una conexión propia. Una primera
/// implementación sí abría la suya — medido (report de esta rama): con una
/// DB en WAL cerrada limpiamente (sin `-wal`/`-shm`) sobre un directorio
/// sin permiso de escritura, `SQLITE_OPEN_READ_ONLY` fallaba con «attempt
/// to write a readonly database» (SQLite necesita crear el `-shm` para
/// leer WAL incluso en solo lectura), y sin el `busy_timeout` que fija
/// `abre_db` corría la misma carrera recall↔index del gate M6
/// (`SQLITE_BUSY`). Reusar la conexión ya abierta —que YA negoció WAL y
/// `busy_timeout`— elimina esa clase entera de fallo por construcción, no
/// solo la enmascara; lo único que queda por degradar aquí es la query en
/// sí (el caso `meta` ausente).
pub fn aviso_kb_root_lectura(conn: &Connection, kb: Option<&Path>) -> Option<String> {
    let kb_abs = std::fs::canonicalize(kb?).ok()?;
    let previo = kb_root_conflicto(conn, &kb_abs).ok().flatten()?;
    Some(format!(
        "estos resultados vienen del índice de otra KB: {previo} (se esperaba {}). \
         Revisa `[index] db` en la config, $EXO_DB o --db.",
        kb_abs.display()
    ))
}

/// Ruta de `ruta_abs` relativa a la raíz de la KB, **siempre con `/`**.
///
/// Pública porque es la cadena exacta que `indexa` compara contra
/// `notas.ruta`: el gate necesita poder aseverar esa igualdad sin reimplementarla.
pub fn ruta_relativa(kb: &Path, ruta_abs: &Path) -> Result<String> {
    Ok(crate::walker::ruta_portable(
        &ruta_abs
            .strip_prefix(kb)
            .with_context(|| {
                format!(
                    "{} no está bajo la raíz {}",
                    ruta_abs.display(),
                    kb.display()
                )
            })?
            .to_string_lossy(),
    ))
}

/// Pone `notas.ruta` en grafía portable. Idempotente: la segunda corrida
/// afecta 0 filas. Devuelve cuántas migró.
///
/// **Solo desde el camino de escritura.** Un índice escrito antes de que
/// `ruta_relativa` normalizara tiene filas con `\`, y esas filas no casan con
/// lo que calcula el incremental: sin esto, la primera corrida tras el cambio
/// ve TODAS las notas como nuevas y todas las filas como borradas, y vuelve a
/// embeber la KB entera.
///
/// `UNIQUE(ruta)` no puede colisionar: una fila tiene un solo separador, no dos
/// variantes de sí misma.
pub fn migra_rutas_portables(conn: &rusqlite::Connection) -> Result<usize> {
    let filas = conn
        .execute(
            r"UPDATE notas SET ruta = replace(ruta, '\', '/') WHERE ruta LIKE '%\%'",
            [],
        )
        .context("migrar notas.ruta a grafía portable")?;
    Ok(filas)
}

fn mtime_de(ruta: &Path) -> Result<f64> {
    let meta =
        std::fs::metadata(ruta).with_context(|| format!("metadata de {}", ruta.display()))?;
    let modificado = meta
        .modified()
        .with_context(|| format!("mtime de {}", ruta.display()))?;
    let duracion = modificado
        .duration_since(UNIX_EPOCH)
        .context("mtime anterior a unix epoch")?;
    Ok(duracion.as_secs_f64())
}
