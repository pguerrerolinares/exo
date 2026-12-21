---
permalink: "{{KB_NAME}}/core/core-index"
title: core-index — mapa de esta KB
tags: [core, indice]
tier: core
semilla: true
---

# core-index — mapa de esta KB

Lo primero que lee un agente al arrancar. Es un índice: una línea por
principio y un enlace al detalle. El arranque lo sirve entero dentro de un
cap de **6.144 B** con un 15% de aire (≤ 5.222 B vivos): ese cap de arranque
manda sobre el techo genérico de nota `core` (8.500 B). Al crecer se le
retiran entradas muertas; las vivas no se comprimen. El orden de "Doctrina
compacta" importa: a cada subagente solo le llegan sus primeros 550 B.

## Contrato de memoria

- Qué va a cada carpeta, dónde va un avance, presupuestos y trinquete:
  [[Contrato de la KB para agentes|AGENTS.md]].
- ANTES del primer Agent/Edit/Write, consulta la KB: mira el Mapa de la KB y
  lanza `exo search "<tema>"` o abre la nota por su ruta. La KB guarda decisiones
  previas que no están en este repo ni en tus pesos.
- Cierra con `exo:document` (delta al canon + append a la bitácora).
- Al morder un techo: parte, rota o consolida. Nunca subas el techo ni
  recortes el delta que ibas a escribir.

## Doctrina compacta

- **Ejecutar > leer**: solo ejecutar verifica verdad; exige el rojo real. → [[La lectura verifica coherencia; solo la ejecución verifica verdad|verificar-ejecutando-no-leyendo]]
- **Fallo silencioso**: un check debe poder ponerse rojo por su caso. → [[El fallo más caro es el que no avisa, y cada forma tiene su remedio|fallo-silencioso]]
- **Recon-first**: mismo error ≥3 veces → verifica el supuesto. → [[En terreno desconocido, verificar el supuesto antes de seguir computando|recon-first]]
- **Orquestador limpio**: delega la lectura y la ejecución voluminosas; el padre detecta y valida, el ejecutor arregla. → [[El padre coordina y valida; el ejecutor implementa|orquestador-limpio]]
- **Pirámide de coste**: `model` explícito (salvo rol con modelo fijo, como `exo:executor`); haiku transcribe, sonnet juzga e integra, Opus la review final de rama. → [[El padre coordina y valida; el ejecutor implementa|orquestador-limpio]]
- **Brief**: la ambigüedad del encargo manda; hechos con ancla `fichero:línea` o marcados SUPUESTO; blindspot pass antes de despachar. → [[La claridad del encargo es el cuello de botella, no la capacidad del agente|el-brief-es-el-cuello-de-botella]]
- **Consultor dictamina, humano firma**: al humano se le trae el dictamen de un consultor fresco y con cita, no la elección; el orquestador solo para ante gate de percepción, scope nuevo o línea roja. → [[El consultor dictamina con cita y el humano firma, no elige|learnings/el-consultor-dictamina-el-humano-firma]]
- **Instrumento validado**: un negativo o "0 resultados" no vale hasta validar el detector con un positivo conocido. → [[Un negativo no vale si el instrumento no está validado|instrumento-validado-antes-de-medir]]
- **Enforcement**: una lección que no acaba en hook, test o gate se ha anotado, no aprendido; mecaniza lo verificable. → [[Una regla que se cita y se ignora es un comentario|la-prosa-no-es-enforcement]]
- **LLM como último recurso**: determinista primero, `null > inventado`; lo que no mide se aparca, no se borra. → [[El LLM es el operador de último recurso, y lo que no mide se aparca|construir-con-llms-y-descartar]]
- **Harness**: hechos de Claude Code y Windows que muerden (hooks, JSONL, `git add -A`, CP-1252); verifícalos contra la versión viva. → [[El harness tiene hechos que muerden en producción: verificarlos contra la versión viva|hechos-del-harness-claude-code]]
- **Evidencia antes que afirmación**, **cambios pequeños en el estilo de alrededor**, **revisión proporcional al riesgo**. → [[Doctrina de trabajo con agentes|core/doctrina]]

## Routing de proceso (plugin exo)

`exo:brainstorm` (diseño antes de código) · `exo:fabrica` (modo libre: de la
idea al plan sin aprobaciones, si el usuario lo pide) · `exo:plan` (spec → plan) ·
`exo:orchestrate` (ejecutar un plan multi-tarea) · `exo:tdd` (test primero) ·
`exo:debug` (bug, atasco o terreno desconocido) · `exo:verify` (antes de declarar hecho) ·
`exo:document` (cierre de sesión) · `exo:distill` (consolidación) · `exo:secciones` (repartir un repo en secciones para fábricas en paralelo). Si la
tarea encaja con una, invócala antes de actuar. Un subagente que ejecuta una
tarea concreta está exento.

## Cores

- **core-index** (esta nota): el único `tier: core`. Sube una nota a `core`
  solo si es lectura obligada en casi toda sesión, y añádela aquí: cada core
  compite por el mismo presupuesto de arranque.

## Proyectos activos

(Ninguno todavía. Una línea por proyecto con nota en `projects/`: qué es y un
puntero a su ficha, sin estado ni capítulos; se retira al cerrarlo.)
