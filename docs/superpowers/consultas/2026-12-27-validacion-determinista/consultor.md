# Nota del consultor — validación determinista para la fábrica (2026-12-27)

> Nota de `exo:consultor` sobre `docs/2026-12-27-validacion-determinista-fabrica.md`
> y la elección de la primera rebanada. Las opciones del brief eran: A, contrato
> de extractores con la deuda como baseline; B, contrato más arreglo de las 6
> fuentes en el mismo PR; C, solo el script de supresiones del lado fábrica; D,
> «fail-to-pass» comprobado por el despachador. `[E]` = evidencia que el
> consultor ejecutó o leyó; `[O]` = opinión. Se siguió su opción E. Los
> desacuerdos de la sección 5 están aplicados al informe.

## 1. Recomendación

Construye A con otra forma (opción E), no B: un PR al piloto solo de tests, con el contrato recorriendo `EXTRACTOR_REGISTRY` y un tercer caso de fallo parcial, y la deuda como xfail estricto. El arreglo de la 77 lo hace después la fábrica, con el gate ya en main. Motivo: B hace que la sesión escriba el arreglo, así que nunca prueba el gate contra un agente, y lo valida con un testigo incompleto.

## 2. Invalidación

- **E cae si** la corrida de la fábrica sobre la 77 toca el fichero del contrato más allá de borrar líneas `pytest.param(..., xfail)`. Instrumento: `git diff base..head -- tests/unit/test_extractor_contract.py`. Entonces el gate no aguanta a un agente y toca B a mano.
- **B gana si** el dueño quiere la 77 cerrada ya y acepta desplegar 6 cambios de conducta en el mismo merge que el gate.
- **Ambas pierden valor si** nadie mira `ainews_extractor_errors_total`. No hay regla de alerta en el repo (grep fuera de `.py`: solo docs archivados).

## 3. Qué medir

1. El contrato con el tercer caso, en `mktemp -d` y sin xfails: rojo solo en las 6 fuentes de deuda.
2. Mutante: `hackernews.py` relanzando en el primer query caído. El tercer caso debe ponerse rojo.
3. Con xfails: `pytest tests/unit/ -q` verde, y `factory-supresiones.sh` lista cada xfail.
4. Tras el merge del dueño: fábrica sobre la 77 (1-3 USD) y el diff del punto 2 de Invalidación.

## 4. Opciones

**E (del consultor).** Tres casos: fallo total, vacío legítimo y «un request falla, el resto responde → 0 errores, breaker cerrado».

- [E] El prototipo mide lo que dice: copia del clon en `mktemp -d`, 16 fallos de 27 en 1,0 s, en las 6 fuentes. Clon sin cambios.
- [E] Tiene un hueco: un mutante de `hackernews.py` pasa los 3 casos del contrato. Ningún test existente de hackernews, arxiv o reddit cubre fallo parcial (grep de nombres).
- [E] Un sondeo del tercer caso falla en main para arxiv, reddit, rss y webscraper. El conteo de requests hay que sacarlo de una corrida limpia: el sondeo saltaba al mutante.
- [E] El test ya existe a medias: `test_total_outage_reaches_metric_and_breaker` en `tests/unit/test_stage_extract.py:173-191`, con la lista fija `["github", "github_search", "huggingface"]`. El PR 75 escribió el testigo correcto y lo ató a lo que arregló. El contrato lo sustituye.
- [E] Los xfails, uno por línea como `pytest.param("rss", marks=pytest.mark.xfail(strict=True, reason="#77"))`: el patrón del script los caza. Un dict `KNOWN_DEBT = {...}` no (0 coincidencias), y sería una supresión invisible.
- [O] Trade-off: la 77 sigue abierta hasta un segundo PR, y la medida espera a que el dueño mergee un PR de solo tests, que despliega sin cambiar el runtime.

**A.** Igual que E sin el tercer caso ni la forma de los xfails. [E] Nace con 16 de 27 casos apagados.

**B.**

- [E] Lanzar no rompe aguas arriba: `run_extraction` captura, cuenta una vez y avisa al breaker. `scripts/backfill.py` usa clases `Historical*` aparte y `src/main.py` no pasa breaker.
- [E] El breaker (3 fallos, 1 h) solo cambia algo en hackernews (30 min) y hackernews_leading (15 min). En rss (60 min), github_search (240) y arxiv (diario) el cooldown vence antes del siguiente poll.
- [E] En hackernews_leading, 45 min de caída pasan a dejar 1 h ciega en el carril cuyo fin es la latencia. Hoy no hay pausa, porque devolver `[]` cuenta como éxito.
- [E] hackernews_leading no comparte breaker ni métrica con hackernews (clave y label son `source_name`). Comparten host, y sus items se guardan como `source="hackernews"`.
- [E] El coste está subestimado: unos 19 tests fijan hoy la conducta vieja en 5 ficheros (grep de nombres tipo `*_error_returns_empty*`, sin webscraper, no ejecutado). El PR 75 cambió 7 para 3 fuentes.
- [E] Tras B, la caída total de un tier de una sola fuente sigue guardándose como run `empty`, que `health_rules.py:27` trata como neutral. El lema solo se cumple en métrica y breaker.
- [O] Lleva decisiones de producto: webscraper pierde el aviso por índice caído, y hay que decidir si un XML o JSON roto en todos los requests es fallo.

**C.**

- [E] El script ya está en el worktree, sin commitear. Sobre los últimos 40 merges del piloto, la sección saldría con contenido en 22 (9 con supresiones, 16 con tests quitados o renombrados).
- [O] Vale como acompañante informativo, no como rebanada.
- [O] No ve supresiones de config (`ignore`, `per-file-ignores`, `--deselect`, bajar `fail-under`) ni un assert editado.

**D.** [E] Cierta en 6 de 6: no habría destapado nada. Exige que el despachador corra tests con Postgres. [O] No va primero.

## 5. Desacuerdos

Con el informe (versión previa a esta nota):

- **§5, «1 … Construida» y «1b … Construida».** Hay un prototipo fuera del repo y un script sin commitear. Nada está en un PR.
- **§1.3, «sale más barato arreglarla que apuntarla».** Cuenta 40 líneas y omite los ~19 tests y las decisiones de producto.
- **§4, «Escribir (~90 líneas)».** Es generalizar un test que ya existe. La lección que falta: un contrato recorre el registro, no una lista.
- **§5, 1b «es la otra mitad de cualquier gate».** Su propia fuente dice que el `noqa` es raro (≤ 1,2 %). El camino frecuente, quitar el aviso y dejar el bug, no lo ve ningún escáner de marcas.
- **§7, cuarto criterio (supresiones en más de la mitad de los PRs).** Ya se cumple en el histórico: 22 de 40. En los 6 PRs de la fábrica, 2. Sepáralo en dos contadores.
- **§7, primer criterio.** Casi infalsable: 11 de los últimos 40 merges tocan `src/extractors/`, y 3 de los 6 de fábrica.
- **§3, Chen.** El abstract dice que el testigo es «post hoc» y que ayudó a 4 de 5 agentes; el informe lo daba sin matiz. El resto de cifras coincide.
- **§3, Blyth.** El abstract da «>40 % → 13 %», no «~43 → ~14».
- **§1.4.** El contrato cubre reddit, desactivada en producción.

Con el brief:

- B como «sin baseline» presupone un contrato completo, y no lo es.
- «Enganche al flujo» no añade nada en A ni en B: la CI ya corre `tests/unit/`. El único enganche nuevo es el script de supresiones.

Solo se leyeron abstracts en arXiv (2612.02421, 2602.17955, 2508.14419, 2406.12952, 2511.21654). Coinciden el 9x de Lee y «dobla la precisión» de SWT-Bench.

Premisas sin verificar: las cifras de cuerpo de los papers (545 PRs y MSR, 470 prompts, recall 20 %, 154 problemas y 1 % de falsos positivos), más Hu (FSE 2025), Distefano y Tricorder, no contrastados por el consultor; `ENABLED_SOURCES` real en producción; si existe alerta externa sobre la métrica; que `sources_dead` no vea morir a hackernews_leading (inferido del `source` guardado); `scripts/test-factory-dispatch.sh` no lo corrió; los 22 fallos en `562afed` no los reprodujo.
