# exo — que el agente use la KB de verdad

**Fecha:** 2026-12-02 · **Estado:** borrador para el dueño.
**Es un delta** sobre `2026-09-30-exo-recorte-mecanismo-design.md`: aquella spec borró `recall-inject` y aceptó como riesgo que "la búsqueda a demanda es casi inexistente". Esta spec ataca ese riesgo sin resucitar la inyección de resultados por prompt.

## 1. Problema medido

Fuente: `~/.exo/state/reflex-log.jsonl` + journals `~/.exo/state/sessions/`, cruzados con el `entrypoint` del transcript (sesiones 2026-11-04 → 2026-12-02).

| Origen | Sesiones | Buscó antes del 1er Agent/Edit/Write | Recibió aviso search-first | Buscó tras el aviso | No buscó nunca |
|---|---|---|---|---|---|
| App (`claude-desktop`) | 51 | 4 | 39 | 15 | 32 |
| Terminal (`cli`) | 16 | 1 | 13 | 4 | 11 |

- El engine está sano (hybrid 1,1 s, fts 0,04 s, `exo doctor` sin fallos). El fallo es de **iniciativa**: < 10 % de sesiones buscan a tiempo, igual en app y terminal.
- El aviso (`Decision::Steer`) se sigue en ~35 %.
- Bug: `search_first.rs:48` solo reconoce búsquedas por `Bash`; en la app la shell principal es `PowerShell` (sesión `2eb9a41f`: buscó por PowerShell y recibió el aviso igual).
- El arranque solo inyecta el contrato (`core/core-index`, 588 B): el agente no sabe **qué** hay en la KB, así que no tiene motivo para buscar.

## 2. Evidencia externa (investigación 2026-12-02)

- **Índice siempre en contexto** gana a herramienta a demanda: Vercel, índice de 8 KB en AGENTS.md 100 % vs skill ≤ 79 % vs nada 53 %; la skill no se invocó en el 56 % de casos (https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals). Única medición seria encontrada; n pequeño.
- **Compromiso explícito** ("forced eval": el modelo declara sí/no por recurso antes de actuar): activación de skills 20 % → 84 % (https://scottspence.com/posts/how-to-make-claude-code-skills-activate-reliably). Muestra pequeña, Haiku.
- **La query la escribe el modelo**, no el prompt crudo (HyDE arXiv 2212.10496; Rewrite-Retrieve-Read arXiv 2305.14283). Coincide con lo medido en K: el prompt crudo fue mala query (54/55 nulas).
- **Mensajes como orden literal y como capacidad que el modelo no tiene** (anécdota, anthropics/claude-code#47565, DeusData/codebase-memory-mcp#69).
- **Deny en PreToolUse** como enforcement: existe, nadie lo ha medido para memoria.

## 3. Diseño: un circuito, cuatro piezas que se apoyan

La sinergia es que las cuatro piezas comparten **un artefacto: el mapa de la KB**. Cada pieza resuelve el fallo que deja la anterior.

```
SessionStart        → MAPA (qué existe)                  — sin él, nadie sabe que hay algo que buscar
UserPromptSubmit    → COMPROMISO contra el mapa          — convierte "si buscar" en una declaración visible
PreToolUse          → BLOQUEO si no hubo consulta        — red para cuando el compromiso se salta
Todos los textos    → DIRECTIVOS                         — orden literal + capacidad ajena al modelo
reflex-log          → MEDICIÓN de las cuatro             — mismo instrumento que §1
```

### 3.1 Mapa de punteros (SessionStart)

- Nuevo bloque `## Mapa de la KB` tras el contrato, generado por el engine (no por el LLM, no a mano).
- Una línea por nota `tier: core|stable` fuera de `archive/` y `_template`: `- <título> — <gancho> · <ruta relativa>`.
- `<gancho>`: campo `description` del frontmatter si existe; si no, la primera frase del cuerpo que no sea cabecera ni frontmatter, recortada a 90 caracteres.
- Agrupado por carpeta (`projects/`, `learnings/`, `core/`). Orden: alfabético (estable entre sesiones → cacheable).
- Cap propio `mapa_cap` (default 4.000 B). Si no cabe, se recorta el gancho antes que la línea; nunca se omite una nota sin decir cuántas faltan (`… y N notas más: exo targets <tema>`).
- Nuevo subcomando de lectura `exo recall --mapa` (mismo texto, para depurar y para tests).
- Coste: ~34 notas hoy ≈ 3,5 KB.

### 3.2 Compromiso por prompt (UserPromptSubmit)

- Nueva entrada `UserPromptSubmit` en `hooks.json` → `exo hook claude UserPromptSubmit` (también Codex si el evento existe allí; si no, `NoSoportado` en la matriz).
- **No busca ni inyecta resultados.** No carga el modelo de embeddings: texto fijo, coste = spawn (~50 ms medido).
- `additionalContext` (≤ 300 B):
  > Antes de actuar, primera línea de tu respuesta: `KB: <ruta del mapa>` o `KB: no`. Si hay ruta, léela o lanza `exo search "<consulta escrita por ti>"` antes de tocar nada. La KB guarda decisiones previas que no están en este repo ni en tus pesos.
- Se omite cuando: el prompt empieza por `/` (slash command), o es un `<task-notification>`/mensaje de otra sesión, o el turno lo inició un hook. Nunca sale con exit ≠ 0 (exit 2 borra el prompt).
- Frecuencia: **cada prompt del usuario**. El texto es idéntico → caché de prompt; el coste es de tokens de salida (una línea).

### 3.3 Bloqueo en search-first (PreToolUse)

- `search_first` pasa de `Steer` a `Deny` **una vez por sesión** (el journal ya garantiza "como mucho un intento"). El segundo intento pasa: si el modelo decide que no hay nada, reintenta y sigue → nunca bloquea en bucle (fail-open).
- Cuenta como "consultó" cualquiera de:
  - `exo search|targets|recall --query` por `Bash` **o `PowerShell`** (arregla el bug);
  - un `Read` de un fichero bajo la raíz de la KB (el mapa invita a abrir por ruta);
  - el journal ilegible (fail-open, como hoy, con `motivo=journal-ilegible`).
- Se mantiene: solo hilo principal (`agent_id` vacío), solo Agent/Edit/Write/NotebookEdit (y equivalentes Codex).
- Texto del deny (directivo):
  > Bloqueado una vez: aún no has consultado la KB en esta sesión. Mira el `Mapa de la KB` y lanza `exo search "<tema>"` o abre la nota por su ruta. Si de verdad no aplica, dilo en una línea y repite la acción: pasará.

### 3.4 Mensajes directivos

- Reescribir el contrato de la plantilla (`engine/kb-template/core/core-index.md`) y el `FALLBACK` de `recall.rs` con el mismo patrón: orden literal + "decisiones previas que no están en el repo ni en tus pesos".
- La KB del dueño (`core/core-index.md`) se actualiza aparte, en la KB, no en este repo.

### 3.5 Medición

Eventos nuevos en `reflex-log`:
- `mapa-emitted` (`bytes=`, `notas=`, `truncado=`),
- `kb-compromiso` (`omitido=<motivo>` cuando no se inyecta),
- `search-first-deny` (sustituye a `search-first` como steer), `search-first-ok` con `via=bash|powershell|read`.

Script `scripts/kb-uso.py` (solo lectura) que reproduce la tabla de §1 por `entrypoint`, por fecha de corte **y por combinación de piezas activas**.

**Atribución por pieza.** Cuatro cambios a la vez no permiten saber cuál mueve la cifra ni cuál quitar si alguna estorba. Por eso:
- Cada pieza con efecto conductual es conmutable en `~/.exo/config.toml`, sección `[uso]`: `mapa`, `compromiso`, `bloqueo` (bool). Ausente = default de la fase en curso. Los textos directivos (3.4) son redacción, no pieza: van con todas.
- El arranque registra `kb-piezas` con `mapa=0|1 compromiso=0|1 bloqueo=0|1` por sesión; `kb-uso.py` agrupa por esa clave.
- Despliegue escalonado contra la línea base (5/67 sesiones):
  - **Fase 1** (1 semana): solo `mapa` (+ fix PowerShell, que no cambia conducta, solo la medida).
  - **Fase 2** (1 semana): `mapa` + `bloqueo`.
  - **Fase 3** (1 semana): las tres.
  Defaults del engine: `mapa=true`, `compromiso=false`, `bloqueo=false`; el dueño sube de fase editando la config.

**Criterio de éxito** (2 semanas de uso real tras instalar): ≥ 50 % de sesiones con consulta antes del primer Agent/Edit/Write **sin contar las que pasan por el deny**, frente al 7 % actual. Si el compromiso (3.2) no mueve la cifra respecto a mapa + deny solos, se retira 3.2 (es la pieza con más coste por turno).

## 4. Fuera de alcance

- Inyectar resultados de búsqueda por prompt (lo que borró la spec 09-30).
- Exponer exo como MCP: en Claude Code queda diferido tras ToolSearch; no ayuda por sí solo.
- Subagente de pre-fetch: sin evidencia publicada.

## 5. Riesgos

- **Búsquedas de relleno** para pasar el deny → se ve en el log (`search-first-ok` seguido de nada leído). Aceptado.
- **`KB: no` automático** → el log de 3.5 lo distingue; criterio de retirada en §3.5.
- **Presupuesto de arranque**: el mapa suma ~3,5 KB fijos; se recorta por `mapa_cap`, no compite con el cap del contrato.
- **Sesiones de solo preguntas** no pasan por PreToolUse: las cubre solo el mapa + compromiso.
- **El mapa sustituye a la consulta en vez de provocarla.** En la prueba real (2026-12-02) el agente respondió solo con títulos y ganchos, sin abrir ninguna nota. Un gancho de 90 caracteres no es el contenido. Mitigación: línea fija bajo el encabezado ("Es un índice, no el contenido: antes de afirmar algo de una nota, ábrela o lanza `exo search`"). `kb-uso.py` no detecta este caso (no lee la respuesta del modelo). **Revisión manual en fase 1:** al cerrar la semana, leer ≥10 transcripts y contar cuántas afirmaciones sobre la KB salen solo del mapa; si es habitual, el mapa debe llevar solo títulos y rutas (sin gancho) o la fase 2 adelanta el bloqueo.

## 6. Verificación

- Tests de engine: `hook_guard_search_first.rs` (deny una vez; PowerShell; Read bajo KB; segundo intento pasa), test nuevo del mapa (orden, gancho, cap, notas omitidas), test de UserPromptSubmit (omisiones, nunca exit ≠ 0).
- Suite `plugins/exo/scripts/test-*.sh` en verde; bump de plugin y engine.
- **Verificación real**: una sesión en la app y otra en la terminal tras reinstalar: el arranque trae el mapa, el primer prompt trae el compromiso, un Edit sin buscar recibe el deny una vez, y el `reflex-log` registra los cuatro eventos.
