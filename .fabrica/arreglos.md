# Arreglos

- INVARIANTE: en `## Cierre` de `plugins/exo/skills/fabrica/SKILL.md`, cada literal `merge: pr`, `merge: auto`, `push: no` va en su propia línea (lista). Comprobación: `awk '/^## Cierre$/{p=1;next} /^## /{p=0} p' plugins/exo/skills/fabrica/SKILL.md | grep -c 'merge: pr\|merge: auto\|push: no'` >= 3.

## e8 — grep -c daba 2, se pedía 3
- Falla: los tres literales estaban en la sección pero `merge: auto` y `push: no` compartían línea; `grep -c` cuenta líneas.
- Causa: la garantía dependía del reflujo del párrafo, no de la estructura.
- Cambio: Cierre reescrito como lista, un literal por línea (así no depende del wrap). Versión del plugin 1.38.0 -> 1.38.1 (gate).
