# Tanda desatendida

**Cuándo usar:** el usuario quiere que sus issues acaben en PR sin nadie
delante, con `scripts/factory-dispatch.sh`. No viaja con el plugin: está en el
repo de exo; sácalo de su `origin/main`, no de un checkout atrasado. Lee el
script entero antes de elegir: qué issues rechaza, qué recibe el agente (título
y cuerpo, no los comentarios) y qué no puede tocar. Cambia el lanzamiento: no
hay sesiones hijas. El resto de `coordinate` sigue valiendo, auditar incluido,
porque estas corridas no las mira nadie.

## Antes de lanzar

- **Dos issues del mismo fichero** son un lote, pero el script hace una rama
  por issue: fúndelas en una, o deja la segunda para después del merge.
- **Un cebo, el primero**: una issue que deba acabar bloqueada, casi siempre
  una decisión pendiente del usuario. Si la fábrica la construye, para la
  tanda: tampoco te fíes del resto.
- **Dificultad a propósito**: los bugs con la causa ya escrita salen casi
  siempre y no dicen si la fábrica sirve. Mete alguna sin causa conocida, y no
  escribas tu hipótesis en la issue.
- **El acierto, por escrito y ahora**: qué contaría como bien resuelto en cada
  issue, y con qué resultado dejaríais de usar la fábrica.
- **Propón la lista y espera el sí del usuario.** Sin él no se lanza, etiqueta
  ni edita nada. Dile qué será público: el script etiqueta y comenta en las
  issues, también en el cebo.

Lánzalas en serie, con `FACTORY_TIMEOUT` y `FACTORY_BUDGET_USD` explícitos (son
por issue). Sigue con la siguiente solo si la anterior dejó la URL de un PR o un
`bloqueada.txt` nuevo en su carpeta; el cebo, solo con lo segundo. El código de
salida no lo distingue: 0 es también «no lancé nada», y 1 es tanto un bloqueo
razonado como un error o el límite de uso, que tumbaría todas las siguientes.

## Cuando vuelve

- **Tests nuevos contra el código viejo**: cópialos sobre la principal sin el
  arreglo; tienen que fallar.
- **Bloqueadas**: lee `.result` en `resultado.json`; el comentario de la issue
  sale recortado. «Ya está arreglada» se contrasta con los comentarios antes de
  cerrar nada.
- **No mergees con la auditoría a medias**, aunque su primer veredicto sea bueno.
- **Lo que el agente vio de paso** está en «Fuera de alcance» del PR o en
  `.result`, también en las bloqueadas: él no puede abrir issues.

## Balance

Contra lo que escribiste antes: mergeadas sin tocar, con retoques, bien
bloqueadas, falladas, e issues cerradas contra abiertas. Un PR retocado no
cuenta como «sin tocar» y un bloqueo correcto va aparte.
