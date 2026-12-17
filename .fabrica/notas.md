# Fábrica — memoria sin humano (campaña `memauto`)

Idea: que la memoria de exo se escriba y se consolide aunque nadie invoque `/document` ni `/distill`.

## Diagnóstico medido (2026-12-17)

Fuente: 411 transcripts de `~/.claude/projects/*/*.jsonl` (2025-12 → 2026-12-17), una sola
máquina y una sola persona (Paul, autor de exo). Scripts: `tasa.py`, `tasa2.py`, `tasa3.py`
(scratchpad de la sesión; no versionados). **No hay telemetría de la empresa en esta máquina**:
«en la empresa nadie los usa» es el informe de Paul, no un dato medido aquí.

- Sesiones sobre el umbral del recordatorio (≥50 líneas o ≥20 KB): **392**. Con `document`: **194 (49,5 %)**.
  Con ≥1 Edit/Write: 192/249 (**77,1 %**). Con ≥5: 151/174 (**86,8 %**).
- Por mes: 09 → 28,6 % · 10 → 49,1 % · 11 → 72,4 % · 12 → 40,0 %.
- `distill`: **13 sesiones** en ~15 semanas (≈0,9/semana).
- **Las 194 pasaron por un turno humano**: 59 con slash tecleado, 100 con «documenta…» en el
  mensaje previo, y el resto son consentimientos («sí», «mergeado», «cerramos») a una oferta
  del agente. Ninguna sale de un evento del harness. El autor, con el hábito hecho, llega al
  77–87 %; quien no conoce exo parte de 0 y no tiene ese turno.
- Sesiones headless (`sdk-cli`): **0 de 65** documentan. No hay humano que diga «sí».
- El recordatorio `Stop` (`document-remind.sh`): `systemMessage` (lo ve la persona, no el
  modelo), **una vez por sesión, en el primer `Stop` que supera el umbral**: sale al principio
  del trabajo, no al cierre. Aparece en 359 de 392 transcripts; 54 % de esas sesiones documentan,
  sin poder atribuirle nada: **no escribe en el reflex-log** (0 eventos de 11.896), así que su
  efecto no es medible hoy.
- El journal por sesión (`~/.exo/state/sessions/`) no registra si la sesión escribió en la KB:
  no existe el denominador «sesiones con trabajo» ni el numerador «con memoria escrita».
- Coincide con lo ya medido en la KB: campaña M (0/240 búsquedas por iniciativa, 0/47 tras el
  aviso), memory packet 8 % de cumplimiento, «una regla que se cita y se ignora es un comentario».
- Restricción ya decidida por Paul (`core/doctrina-agentes.md`): la KB markdown en git es la
  única fuente de verdad; auto-memory nativa de Claude Code OFF. La captura automática escribe
  en la KB, no en un almacén paralelo.

## Decisiones

- Decisión: nombres `memauto-v1` (plan, escenarios, guiones, tag `fabrica/memauto-v1`) — hay otra campaña de fábrica hoy en exo que ya usa `v1` (worktree `fabrica-v1`, `~/.fabrica/exo/*-v1`) — si está mal, un tag con nombre raro.
- Decisión: no se abre worktree `fabrica-vN`; se trabaja en el worktree de la sesión (`claude/fabrica-document-distill-1a1119`), que ya parte de la punta local de `main` (ec54aca) — evita anidar worktrees — si está mal, nada.
- Decisión: no se mergea a `main` local al terminar; queda rama + tag — exo es público y en uso, y el encargo dice que Paul decide qué sale; mergear es un `git merge --ff-only` de su mano — si está mal, un comando.

## Prior art (2026-12-17; [V] verificado en fuente por el scout, [M] de memoria)

| Qué | Veredicto | Por qué |
|---|---|---|
| Sleep-time compute, arXiv 2504.13171, y «Dreaming» de Letta [V] | inspirarse | Patrón: consolidar en segundo plano, disparado al compactar o tras N pasos, con review antes de aplicar. Sus números (5x menos cómputo, +13/+18 %) son de razonamiento matemático, no de calidad de KB. |
| MemGPT/Letta, arXiv 2310.08560 [M] | inspirarse | Escribir «en caliente» depende de que el modelo se acuerde: el mismo fallo. Vale el aviso de presión de memoria (≈ `PreCompact`). |
| claude-mem (Apache-2.0, no AGPL) [V] | inspirarse | El hook solo encola y un worker externo destila; tag `<private>`. SQLite opaco, append-only, sin tiers ni canon; no mide nada («not a measured recall»). |
| Auto-memory de Claude Code, Codex, Windsurf, Cursor [V/terciario] | inspirarse (Codex: elegibilidad por ociosidad, consolidación diferida, techo duro) / ignorar como sustituto | Todas son locales por usuario; ninguna resuelve una KB de equipo en git. |
| Mem0 2504.19413, Generative Agents 2304.03442, LongMemEval 2410.10813 [V abstract] | inspirarse | Consolidar como operación delta contra lo existente; registro crudo + reflexión diferida. |
| arXiv 2505.16067 (experience-following) y MINJA 2503.03704 [V abstract] | adoptar como restricción | Una memoria errónea auto-escrita se re-recupera y se compone; el contenido de tools/web de un transcript puede envenenar una KB compartida. Lo automático no toca canon sin filtro. |

Hechos del harness [V en code.claude.com/docs/en/hooks]: `SessionEnd` existe (`reason`, `transcript_path`),
no bloquea y tiene **1,5 s de presupuesto compartido que el `timeout` de un hook de plugin no sube**;
`PreCompact` existe (`trigger` manual|auto); `"async": true` solo en hooks `command` y `claude -p` los
mata al cerrar («start a fully detached process»); `Stop` puede bloquear (`stop_hook_active`, tope 8);
`transcript_path` se escribe asíncrono; `claude -p` sin recursión: `--settings '{"disableAllHooks": true}'`
(mantiene login) o `--bare` (exige API key).
No hay evidencia medida de calidad de KB para ningún sistema de captura automática en coding agents.
