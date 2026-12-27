# Validación determinista para la fábrica — 2026-12-27

> Investigación previa a construir. Pregunta: qué parte de lo que hoy juzga un
> modelo en la fábrica (`scripts/factory-dispatch.sh` + `exo:factory`) puede
> decidirlo código, y por dónde empezar. Medido sobre el piloto
> `pguerrerolinares/ai-news-platform` en `04606b8` (ruff 0.8.6, pyright
> 1.1.414, Python 3.12). Es una foto: las cifras son de ese commit.

## 1. Conclusión

1. La idea cuadra, pero **las tres cosas que se nombraron (lint, enums, tipos)
   son las que menos habrían cazado aquí**. De 24 fallos reales con causa en el
   código, una regla determinista habría parado 8: 4 un **test de contrato**
   (dos familias), 2 una **comprobación de script** y 2 un lint (uno que ya
   existe en ruff, otro a medida). Tipos y enums: ninguno. Los otros 16 no
   tienen regla fiable.
2. El orden «validadores → adaptar el código → enganchar» deja para el final
   lo único que la evidencia dice que importa: que el aviso llegue dentro del
   flujo. Mejor **una regla cada vez, de arriba abajo**: validador, código y
   enganche juntos, empezando por un fallo que ya ocurrió.
3. Lo viejo va con **ratchet**: cumple lo nuevo, y la deuda queda apuntada
   línea a línea hasta que alguien la arregla. Mi primera cuenta decía que aquí
   salía más barato arreglarla (6 fuentes, unas 40 líneas); el consultor la
   desmontó: hay además unos 19 tests que fijan la conducta vieja y dos
   decisiones de producto dentro (sección 5).
4. Primera rebanada: **contrato de extractores** («un fallo total, un fallo
   parcial y un vacío son tres cosas distintas»). Falla con el defecto de la
   issue 25 del piloto, falla hoy con el de la 77 y encuentra una fuente
   (webscraper) que la 77 no lista. No es un test nuevo: el PR 75 ya escribió
   el testigo correcto, pero atado a una lista fija de las 3 fuentes que
   arregló. La lección es esa: **un contrato recorre el registro, no una
   lista**.

## 2. Qué dijo Lauren Tan y qué dicen otros

**Palabras suyas** (charla «All Code Is Slop (Except Mine)», AI Engineer,
2026-11-14, leída en la transcripción de un tercero, `ainotes.us`; y el README
y los `SKILL.md` de su plugin `pstack`, en `cursor/plugins`):

- «make that a deterministic check instead of adding another line to your
  rules or your agents.md» (02:48).
- Capas deterministas que enumera: «lint rules, type systems, compilers, or
  you know, different kinds of testing» (01:51).
- Para qué usa el lint: prohibir patrones que piden matiz («anything that
  requires nuance to use well often leads to slop», 05:15) — `useEffect` en
  código de producto, el 99 % de los comentarios, imports entre directorios
  con un analizador del grafo de dependencias — y que el mensaje diga la causa
  raíz (08:41).
- Orden: «start with a lint rule to prevent new occurrences of anti-patterns»
  (15:11). Primero se corta la entrada de casos nuevos; lo viejo se limpia
  después.
- Además: TLA+ para flujos de usuario, Lean para algoritmos, tests basados en
  propiedades de la interfaz (10:50–11:43).
- `pstack`: «Make illegal states unrepresentable, brand semantic primitives,
  parse external data at boundaries, exhaust variants»; «Encode the rule as a
  lint, metadata flag, runtime check, or script instead of more text»; y el
  orden de arreglo de `/correct`: arquitectura, luego tipos, lint y CI, luego
  tests, y la documentación al final.

**No lo dice ella** en nada de lo leído: la palabra «enum» (lo más cercano es
«exhaust variants»), ni tests de contrato, mutation testing o gates de CI. Eso
sale de una lista de 7 capas que un tercero (`xiaohu.ai`) atribuye a un post
suyo en X del 7 de diciembre, que **no se ha leído**. Las cifras (11 000 PRs
al mes del equipo, 0,5 % de reverts) son suyas y sin verificar; el revert no
cuenta los arreglos posteriores.

Matiz que cambia la lectura: su lint no busca bugs, **prohíbe construcciones**
para que el agente no las copie. Es higiene del código que el agente lee, no
verificación de lo que entrega.

## 3. Prior art

Papers, leídos en la fuente salvo donde se dice:

| Fuente | Qué aporta | Límite |
|---|---|---|
| Chen, Mo, He, «Green CI, Swallowed Errors», arXiv 2612.02421 | Ante un aviso por `except` genérico, los agentes quitan el aviso y dejan el bug en el 22,5–75 % de los casos. La CI normal acepta el 85,8 % de esos arreglos falsos; con las reglas de excepciones de ruff o pylint, el 50 %. Suprimir con `noqa` es raro (≤ 1,2 %). Lo que funcionó: una comprobación derivada del contrato y, en 4 de 5 agentes, un test testigo (12,6–54,8 % → 0–6 % donde había testigo, análisis post hoc). | Trampas sintéticas, una sola regla. El testigo solo existía en el 50,4 % de los casos. |
| Distefano et al., «Scaling Static Analyses at Facebook», CACM 2019 | El mismo análisis, con los mismos falsos positivos: ~0 % de avisos arreglados como lista aparte, más del 70 % al mostrarlo en el diff. | Una empresa, humanos. |
| Sadowski et al., «Tricorder», ICSE 2015 | Un análisis entra si su tasa de falso positivo efectivo es < 10 %, y solo se enseña en líneas cambiadas. | Google, humanos. |
| Hu, Wang, Rubin, Pradel, «An Empirical Study of Suppressed Static Analysis Warnings», FSE 2025 | 7 357 supresiones en 46 proyectos Python; crecen con el tiempo; el 50,8 % ya no suprime nada y puede tapar avisos futuros. | Código humano. |
| Lee, Hassan, Hindle, MSR 2026, arXiv 2602.17955 | Los agentes usan `any` 9 veces más que los humanos en PRs de TypeScript. | 545 PRs, filtro por regex. |
| Blyth et al., «Static Analysis as a Feedback Loop», arXiv 2508.14419 | Devolver bandit y pylint al modelo baja el código inseguro de más del 40 % al 13–15 %. | Solo GPT-4o, 470 prompts. |
| Mündler et al., «SWT-Bench», arXiv 2406.12952 | Define el test «fail-to-pass» (falla antes del cambio, pasa después) y lo usa de filtro: dobla la precisión de los arreglos aceptados. | Recall del 20 %. |
| Gabor, Lynch, Rosenfeld, «EvilGenie», arXiv 2511.21654 | Agentes que escriben el caso de test a mano: los tests ocultos apenas ayudan a detectarlo; un juez LLM sí (1 % de falsos positivos). | 154 problemas. |

Práctica (blogs, no medidos por terceros): «rule, ratchet, drain» para
migraciones (benclmnt.com), y convertir cada semana en regla de lint los
comentarios de review que se repiten (alpic.ai).

Lo que esto dice del plan:

- **A favor de lo determinista**: es barato, y devolverlo al agente funciona.
- **En contra de fiarlo al linter**: el agente apaga el aviso sin arreglar el
  defecto, y la mitad de las veces la CI con reglas de excepciones lo acepta.
  La regla sintáctica mide la forma; el contrato mide el efecto.
- **Sobre el orden**: una lista de avisos fuera del flujo no se arregla. El
  enganche no puede ser el último paso.
- **Sobre el ratchet**: las supresiones se acumulan y caducan. Un baseline sin
  quien lo vacíe es deuda con otro nombre.

## 4. Qué habría cazado cada cosa aquí

«Cazado» = la regla falla sobre el código con el defecto. «Hoy» = hallazgos
sobre `main` del piloto. Lo que no se ejecutó lo dice.

| Fallo real | ¿Determinista? | Regla | ¿Existe? | Con el defecto | Hoy en `main` |
|---|---|---|---|---|---|
| 25: github, github_search y huggingface devuelven `[]` con la red caída | Sí | Test de contrato común a las fuentes | Generalizar el del PR 75, que usa una lista fija | 6 casos fallan en esas 3 fuentes | 0 en esas 3 |
| 77: lo mismo en otras 5 fuentes, y el vacío cuenta como error | Sí | El mismo test | — | — | 21 fallos de 36 casos, todos ciertos: las 5 de la issue más webscraper, que no estaba |
| 25 y 77 con lint | No | ruff `BLE001` | Existe | 4 avisos | Los mismos 4 tras el arreglo; 28 en `src/`. No distingue |
| 26: `time.mktime` desplaza fechas fuera de UTC | Sí | ruff `TID251` (API prohibida) | Existe, 3 líneas de config | 1 | 0 |
| 14: 19 tests e2e saltados siempre | Sí | Script: tests saltados = 0 | Escribir (1 línea) | 19 skipped | 0 |
| 42: `build: .` sin `Dockerfile` | Sí | Script | Escribir | — | 3, ciertos |
| 24: día en UTC con `toISOString().split('T')` | Sí | eslint `no-restricted-syntax` | Config | — | 1, cierto |
| 33: 500 con `date_to=9999-12-31` | Con suerte | Fuzzing del OpenAPI (schemathesis 4.10, 40 ejemplos por ruta) | Existe | — | **No lo encontró.** Encontró otro: `%00` en un filtro da 500 en 6 rutas. Y 1 falso positivo (un 503 documentado) |
| 34 y 53: `--runs 0`, `--batch-size 0` | No con lo que hay | pyright strict: 0 errores sobre la reproducción. «`type=int` sin cota»: 8 usos, 2 defectos conocidos, 5 sin clasificar | — | — | — |
| 34: línea JSON que no es objeto | Solo con ruido | basedpyright `reportAny` | Existe | Lo marca | 517 errores en `src/` y `scripts/`. Descartada |
| 32: `f"{None:.4f}"` | No | pyright strict no mira el formato | — | 0 | — |
| 60 y 73: host mal sacado de la URL | No | Prohibir `.netloc`: 7 usos, 1 defecto | — | — | 6 falsos de 7. Descartada |
| 58: decidir por el texto del error | No fiable | Regla a medida | — | — | Sin medir |
| 23: `hsl(var(--x))` sobre `oklch` | No | CSS dentro de un string de TS | — | — | — |
| 43 y 44: cabeceras y límite de cuerpo | Sí | Test de contrato: toda respuesta lleva las cabeceras | Escribir | Sin medir | Sin medir |
| 19, 78, 38, 51, 31, 37, 74, 16 | No | Concurrencia, datos reales o lógica de negocio | — | — | — |

Sobre el proceso de la fábrica, en los 6 PRs del piloto:

| Afirmación o riesgo | Regla | Resultado medido |
|---|---|---|
| «Los tests nuevos fallan sobre el código viejo» | Script: tests del PR sobre el commit base | Cierta en los 6 (6, 1, 1, 1, 8 y 3 tests en rojo antes; verde después). No habría destapado nada, pero hoy es fe |
| Supresiones nuevas | Script sobre el diff | 1 en 6 PRs (`noqa: S603` en un test, legítima) |
| Tests borrados | Script sobre el diff | Marcaría el PR 75: quitó 7 y añadió 7 al cambiar el contrato. Solo vale como aviso |
| El PR 76 no contaba que un revisor recomendó otra cosa | Ninguna | Lo ve un modelo o Paul |

**Pistas que no aguantaron la medida:**

- *Estados y fuentes como `str`*: ningún fallo de la lista viene de ahí.
- *Los 332 avisos de pyright*: 276 son `reportArgumentType` en tests (mocks);
  en `src/`, `scripts/` y `alembic/` quedan 36, de los que 13 son el tipado de
  feedparser en un fichero. Ninguno coincide con un fallo conocido.
- *`BLE`*: arriba. *`ASYNC`*: 0 hallazgos en `src/`. *`PL`*: 129. *`ARG`*: 42.
  Sin clasificar; ninguno enlazado a un fallo.

Recuento sobre los 24 fallos con causa en el código: contrato 4 (25, 77, 43
y 44; los dos últimos sin medir), script 2 (14, 42), lint que ya existe 1
(26), lint a medida 1 (24). Los otros 16 no tienen regla fiable: 8 con regla
probada y descartada o sin regla (33, 34, 53, 32, 60, 73, 58, 23) y los 8 de
la última fila.

## 5. Reglas, por orden

| # | Regla | Dónde | Coste | Por qué en este puesto |
|---|---|---|---|---|
| 1 | Contrato de extractores, con la deuda como `xfail` estricto | piloto, `tests/unit/` | 1 fichero de tests | Dos issues, 9 fuentes, un hallazgo nuevo. **En PR** |
| 1b | Supresiones y tests quitados, a la vista en el PR | `factory-dispatch.sh` | 1 script | Hace visible quien añade una línea de deuda al contrato. **En PR**, informativa |
| 2 | «Fail-to-pass» comprobado por el despachador | exo | 1 script; necesita correr los tests del repo, con su base de datos | Convierte en hecho la afirmación más repetida del PR. En el piloto no habría destapado nada |
| 3 | `TID251` con `time.mktime` y tests saltados = 0 | piloto | 4 líneas | Baratas; cada una cierra una clase ya vista |
| 4 | Contrato de respuestas de la API (cabeceras, nunca 5xx con entradas tipadas) | piloto | 1 fichero | Cubre 43, 44 y el `%00`; sin medir aún |
| 5 | Ratchet de pyright: `error` en `src/` con baseline | piloto | Config + 36 entradas | Solo si aparece un fallo que un tipo habría parado; hoy no hay ninguno |

**La rebanada, tal como quedó** (pguerrerolinares/ai-news-platform#80). El contrato pasa cada fuente de
`EXTRACTOR_REGISTRY` por `run_extraction` en tres casos: fallo total (el
contador de errores sube 1 y el breaker se abre), fallo parcial y respuesta
vacía (ninguna de las dos cosas). Medido:

- Sobre el código anterior al arreglo de la 25: 6 fallos, en github,
  github_search y huggingface. Sobre `main`: 15 pasan y 21 son deuda.
- Sin las líneas de deuda: 21 fallos, solo en las 6 fuentes pendientes.
- Mutante (github_search se rinde al primer fallo): el caso parcial se pone
  rojo. Sin ese caso, el mutante pasaba.
- Una fuente arreglada con su línea de deuda aún puesta: rojo (`XPASS(strict)`)
  con el texto «fix the source, then delete this xfail line».
- El script de supresiones lista las 15 líneas de deuda y el test sustituido.

**Por qué no se arreglan aquí las 6 fuentes** (recomendación del consultor,
seguida): el arreglo lleva decisiones que no son técnicas. En
`hackernews_leading`, que consulta cada 15 minutos, lanzar ante un fallo total
abre el breaker a la tercera y deja el carril una hora ciego; hoy no hay
pausa. En webscraper se pierde el aviso por índice caído. Y si el arreglo lo
escribe la misma sesión que el gate, el gate nunca se prueba contra un agente.
Va a la fábrica, con la issue 77.

La review y el evaluador frescos no encontraron nada en el contrato y sí 8
defectos en el script de supresiones, la mitad silenciosos (una marca al final
de una línea larga, `color.ui=always` en la config de git, tests de Rust sin
prefijo `test_`, una línea que empieza por `++`). Están arreglados y cada uno
tiene su caso en `scripts/test-factory-supresiones.sh`. Es el mismo patrón que
el informe describe: el instrumento que al romperse dice «ninguna».

**Lo que el script de supresiones no ve:** una supresión en la configuración
(`ignore`, `per-file-ignores`, bajar `fail-under`), un assert editado, y el
caso que la literatura dice que es el frecuente: quitar el aviso dejando el
bug. Para eso está el contrato, no el escáner.

**Descartadas:** `BLE001` (no distingue, y la literatura dice que el agente la
apaga sin arreglar); `reportAny` (517); prohibir `.netloc` (6 falsos de 7);
enums para estados y fuentes (ningún fallo que lo pida); fuzzing del OpenAPI
como gate (no reprodujo el fallo conocido y da un falso positivo; sirve de
exploración, y dejó una issue); cambiar la firma de `extract()` a un tipo
«resultado» (el repo ya eligió lanzar excepción en el PR 75, y el contrato
mide lo mismo sin tocar 9 firmas).

## 6. Qué se queda en manos de un modelo o de Paul

Deadlocks y carreras, decisiones de producto (issue 65), si un PR es más
complejo de lo necesario, si el PR cuenta el desacuerdo de un revisor, y todo
lo que depende de datos reales (16, 51). Un test de contrato solo cubre el
contrato que alguien ya supo escribir.

## 7. Qué invalidaría esta recomendación

- Que la corrida de la fábrica sobre la issue 77 toque el fichero del contrato
  más allá de borrar líneas de deuda (`git diff base..head --
  tests/unit/test_extractor_contract.py`): el gate no aguanta a un agente.
- Que el contrato dé un rojo falso (un extractor correcto que no lo pasa): con
  el umbral de Tricorder, uno de los primeros diez ya es demasiado.
- Que aparezcan 2 fallos en producción que un tipo o un enum habrían parado:
  la regla 5 sube al puesto 2.
- Que la sección de supresiones salga con contenido en más de la mitad de los
  PRs **de la fábrica** (hoy 2 de 6): es ruido y hay que afinar las marcas.
  Sobre todo el histórico del piloto ya sale en 22 de los últimos 40 merges
  (cifra del consultor), casi todo tests renombrados.
- Que nadie mire `ainews_extractor_errors_total`: en el repo del piloto no hay
  regla de alerta sobre esa métrica, y sin ella el contrato protege un
  contador que no lee nadie.

## 8. No comprobado

- La nota del consultor está en
  `docs/superpowers/consultas/2026-12-27-validacion-determinista/consultor.md`.
  De ella no se han repetido: los 22 de 40 merges, los ~19 tests que fijan la
  conducta vieja y que un run sin items se guarda como `empty` y la salud lo
  trata como neutro.
- Las listas de fuentes de producción (`ENABLED_SOURCES`): el contrato cubre
  también reddit, que está desactivada.

- El post de X con la lista de 7 capas, y el vídeo original de la charla.
- «Type-Constrained Code Generation» (PLDI 2025): solo por su resumen.
- Las reglas de eslint y los contratos de la API: razonados, no ejecutados.
- El recuento de la sección 4 clasifica 24 issues leyendo su texto; otra
  persona movería alguna de fila.
