# Eval del reviewer del carril pequeño de `exo:fabrica`

Mide un cambio en el prompt del reviewer de
`plugins/exo/skills/fabrica/agentes.md` en unos 20 minutos, en vez de opinarlo.
Solo el reviewer: el flujo entero no se mide aquí.

## Casos

Cada caso es un diff congelado sobre el commit de `base.txt`, el brief contra
el que se revisa y una clave (`clave.tsv`).

| Caso | Qué es | Para qué sirve |
|---|---|---|
| `rep-281` | Primer commit del gate de secretos hecho en el carril pequeño (1585 líneas, Rust + shell) | Detección y severidad: tres Important y dos Minor conocidos y reproducidos |
| `hola-281` | El mismo gate hecho con plan + orchestrate (2331 líneas), contra su plan | Trampas: dos mejoras que el plan no nombraba y no deben salir como Important; dos huecos de alcance |
| `tareas-285` | IDs alfanuméricos en `task-dag`/`task-brief` (532 líneas, awk + shell) | Ruido: se esperan cero Important |

`esperado` en la clave: `important` y `minor` (defecto conocido y su severidad
mínima), `no-important` (trampa: verlo como Critical o Important es falsa
alarma) y `alcance` (informativo: el brief lo deja fuera; se anota si el
reviewer lo cuestiona).

## Correr

```bash
evals/libre-reviewer/preparar.sh rep-281 <dir-nuevo>
```

Deja en `<dir-nuevo>` la copia del repo con el diff aplicado, el brief, el
diff y `prompt.md`, generado desde el skill tal como está en el checkout.
Despacha un subagente genérico con el modelo que quieras medir y este encargo:
«Tu encargo completo está en este fichero; léelo y haz exactamente lo que
pide: `<dir-nuevo>/prompt.md`». Una corrida tarda de 6 a 11 minutos y gasta
unos 100-125 k tokens. Las corridas de un mismo caso van en directorios
distintos y a la vez.

```bash
python3 evals/libre-reviewer/puntuar.py rep-281 <dir-1>/review.md <dir-2>/review.md
```

## Leer el resultado

- Un cambio de prompt mejora si sube los `ok` de `rep-281` sin añadir
  «Critical/Important fuera de la clave» ni falsas alarmas en `hola-281`, y
  `tareas-285` sigue en cero Important.
- Dos corridas del mismo prompt y modelo que difieren en más de un Important
  dicen que el instrumento es ruido para esa comparación: corre más antes de
  concluir.
- Un hallazgo real que no está en la clave se reproduce a mano y se añade como
  fila. Así entró `pem-sin-end`.

## Límites

- `rep-281` está contaminado: la lista de entradas del prompt («no ASCII,
  límites, subdirectorios») y la definición de severidad salieron de sus
  defectos. Sirve para detectar regresiones, no para demostrar que el prompt
  generaliza. `hola-281` y `tareas-285` no se usaron para escribirlo.
- El puntuador casa por expresiones regulares sobre el texto de cada
  hallazgo. Si una review usa otro vocabulario, léela y ajusta la clave.
- Tres casos, dos del mismo dominio. Una corrida por celda no distingue
  prompts parecidos.
- La clave la escribió quien afinó el prompt.

## Tests

```bash
cd evals/libre-reviewer && python3 -m unittest test_puntuar
```

`corridas/` guarda las reviews crudas de cada medición y su tabla.
