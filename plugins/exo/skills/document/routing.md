# Contrato de routing v2

**Cuándo cargar:** al decidir a qué nota y sección va cada pieza extraída
de la sesión (Paso 2 de `SKILL.md`). Destilado de
`~/.claude/commands/documenta.md` (comando propio, no MIT).

Los nombres concretos de notas de la instancia (el destilado canónico de
un proyecto, la nota de backlog, la nota de perfil del dueño, la nota de
doctrina de agentes) no se hardcodean aquí — resuélvelos vía probe contra
la KB de la instancia (`exo targets` o una búsqueda). Esta tabla usa
placeholders entre corchetes.

## Destino por tipo de pieza

| Tipo de pieza | Destino | Modo |
|---|---|---|
| Avance de proyecto con frente activo | `[destilado canónico del proyecto]` | delta: el estado sustituye, no narres; con la nota ≥85 % de su techo (`wc -c`), solo la línea de estado |
| — el mismo avance, para historial | `[bitácora del proyecto]` | append ≤15 líneas bajo cabecera única `## AAAA-MM-DD — <tema concreto>` + hechos + wikilinks al canon; el puntero del canon la cita |
| Item de backlog que se cierra | `[nota de backlog]` | edita `[ ]`→`[x]` en UNA línea, sin duplicar el detalle |
| Item de backlog nuevo | `[nota de backlog]` | añade `[ ]` |
| Síntesis transversal (aplica a ≥2 proyectos) | `[nota(s) de learnings o de doctrina]` | edita o append, según cuánta doctrina ya exista |
| Decisión, patrón u opinión sobre el propio dueño | `[nota de perfil del dueño]` | edita — nunca nota nueva |
| Proyecto o tema nuevo | nota nueva en su directorio de proyectos | crea |
| Research standalone | nota nueva en su directorio de research | crea |
| Regla **mecánica** (verificable, sin juicio) | antes, las tres preguntas de abajo; si es regla, además, `## Reglas duras`: la de un repo, en su nota canónica; la transversal, en `core/reglas-duras.md` | una línea `- ` de ≤300 B, máximo 10 por sección sin contar las que llevan un `cuando:` válido, con una sublínea indentada opcional `check: <ruta>` (lo que la impone en el repo) o `check: juicio` (no hay check posible), que no cuenta para el tope ni se entrega; se inserta en su posición según la rúbrica de abajo y, si la sección está llena, la rúbrica decide cuál sale — nunca se anexa al final de una sección llena |
| Decisión que merece nota canónica propia | nota nueva | crea — es la excepción, no la regla |

**El core es solo lo general.** Nada que valga para un único proyecto va a una nota `core` ni a `core-index`: ni su estado (frentes, versiones, qué está congelado), ni sus capítulos, ni su doctrina local. Caduca, y el core se inyecta o se lee primero. Va al canon del proyecto o al backlog.

## Antes de escribir una regla

Tres preguntas, en orden; la primera que diga sí decide:
1. ¿El acto se reconoce por un comando, una ruta o el lanzamiento de un subagente? Regla con otra sublínea indentada (tras `check:`, si lo lleva): `cuando: shell <regex>`, `cuando: fichero <regex>` o `cuando: agente` (gramática en `../../README.md` § Canal de reglas duras). Se entrega sola cuando la llamada casa y no ocupa sitio en el tope, salvo que alguna máquina con la KB tenga un engine anterior a 0.26. Se entrega una vez por sesión: una regex que no casa con el acto real la deja sin entregar, y una ancha la gasta antes, sin aviso. Para un commit, `^git( -[cC]( \S+)?)* commit( |$)`: `^git commit` se salta `git -C <ruta> commit`, y `^git\b.* commit` casa con `git log --grep commit`. Comprueba que sale en `triggered` de `exo rules --cwd <repo> --json`.
2. ¿Puede imponerla un test o un lint del repo? Issue en ese repo, no regla.
3. ¿Es fricción de un skill de exo? Issue en el repo de exo, que es público: sin datos de la KB ni del proyecto.

Si ninguna, regla sin `cuando:`. Busca issues duplicadas antes de abrir; la que no puedas abrir (sin acceso, repo ajeno) va al resumen como pendiente.

## Rúbrica de reglas duras (sección llena)

Se ordena la sección entera (sin las reglas con `cuando:` válido, que no ocupan sitio) más la nueva con estas claves, en este orden, y sale la última. Sustituye a «posición de prioridad».
1. **Veto:** una regla, nueva o ya presente, con violación observada en la transcripción de la sesión no sale y va por encima de las que no la tienen. Si todas las candidatas lo tienen, el veto deja de decidir: sale la última por choque, coste y fichero, y la bitácora dice «veto saturado: salió `<regla>` pese a violación observada» y propone al dueño convertirla en gate o partir la nota.
2. **Choque:** P (paso extra) > D (prohíbe el default) > E (el repo la encarna). Si hay criba A0 medida, el dato sustituye al juicio: `no_cumple` cuenta como P/D (conserva la etiqueta de juicio si es P/D; si no, D) y `cumple` como E.
3. **Coste:** alto > medio > bajo. Una P de coste bajo va por encima de una D de coste alto.
4. **Orden de fichero** desempata. La desplazada se queda en la prosa; anota en la bitácora «salió `<regla>` por `<criterio>`».
5. Si el choque no se puede responder (regla ambigua), la nueva entra por coste y orden de fichero, y la bitácora lo dice.

## Frontmatter

Toda nota escrita o editada lleva `tags` (temas/proyecto) y `tier`:
`core` = lo general: identidad del dueño, doctrina transversal y punteros, nunca estado de un proyecto; `stable` = canon de un
proyecto vivo; `log` = bitácora append-only. El tier de una nota nueva se
decide por su función en la tabla de arriba, no por adivinanza.

## Wikilinks

`[[...]]` es contrato load-bearing: el title de la nota es su id de
enlace. Reusa el title EXACTO de la nota existente al enlazar — un title
ligeramente distinto rompe el grafo en vez de apuntar a la nota real.

## Caveat de concurrencia

Editar la MISMA nota canónica desde dos sesiones a la vez puede pisar una
edición (riesgo a nivel de fichero, no del motor de búsqueda/index). Los
ficheros de bitácora (uno por proyecto, append-only) son más seguros
frente a esto — de ahí el sesgo del Paso 3 hacia `append` sobre
`find_replace`/`replace_section`.
