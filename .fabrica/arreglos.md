# Arreglos

- INVARIANTE: en `## Cierre` de `plugins/exo/skills/fabrica/SKILL.md`, cada literal `merge: pr`, `merge: auto`, `push: no` va en su propia línea (lista). Comprobación: `awk '/^## Cierre$/{p=1;next} /^## /{p=0} p' plugins/exo/skills/fabrica/SKILL.md | grep -c 'merge: pr\|merge: auto\|push: no'` >= 3.

## e8 — grep -c daba 2, se pedía 3
- Falla: los tres literales estaban en la sección pero `merge: auto` y `push: no` compartían línea; `grep -c` cuenta líneas.
- Causa: la garantía dependía del reflujo del párrafo, no de la estructura.
- Cambio: Cierre reescrito como lista, un literal por línea (así no depende del wrap). (La subida a 1.38.1 fue un error: ver e1.)
- INVARIANTE: la versión del plugin es 1.38.0 en `plugins/exo/.claude-plugin/plugin.json`, `plugins/exo/.codex-plugin/plugin.json` y `.claude-plugin/marketplace.json` (objetivo_version del plan). Comprobación: `jq -r .version plugins/exo/.claude-plugin/plugin.json plugins/exo/.codex-plugin/plugin.json; jq -r '.plugins[0].version' .claude-plugin/marketplace.json` imprime 1.38.0 tres veces.

## e1 — versión 1.38.1 en vez de 1.38.0
- Falla: las tres versiones decían 1.38.1; el plan pide 1.38.0.
- Causa: el arreglo de e8 subió la versión creyendo que el gate lo exigía; el gate (`BASE=origin/main`) solo pide subir respecto a origin/main (1.37.1), y 1.38.0 ya cumple.
- Cambio: las tres vuelven a 1.38.0. No volver a subir la versión por arreglos dentro de esta rama sin cambiar el plan.
