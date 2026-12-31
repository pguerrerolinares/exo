# Tanda desatendida

**Cuándo usar:** el usuario quiere que sus issues acaben en PR sin nadie
delante, con `scripts/factory-dispatch.sh`. No viaja con el plugin: está en el
repo de exo; sácalo de su `origin/main`, no de un checkout atrasado. Lee el
script entero antes de elegir: qué issues rechaza, qué recibe el agente (título,
cuerpo y comentarios del dueño, no los de otros) y qué no puede tocar. Cambia el
lanzamiento: no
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
por issue). Decide por el código de salida:

- **0**, hay PR, o **1**, bloqueada o resuelta: sigue con la siguiente. El cebo
  pide más: un `bloqueada.txt` en su carpeta. Sin él, el 1 es un bloqueo del
  script (tiempo, presupuesto, ficheros protegidos, secretos), no una decisión
  del agente.
- **3**, el agente acabó con error (límite de uso, caída del servicio) o la
  máquina lo mató antes de tiempo (falta de memoria): para la
  tanda, porque las siguientes caerían igual. La issue vuelve a como estaba, sin
  comentario; la causa está en `resultado.json` y `stderr.log` de su carpeta.
- **4**, no lanzó nada: otra corrida en marcha, tope de PR o ninguna issue
  lista. Lo dice en stderr.
- **2**, uso o entorno: arréglalo antes de seguir. También si no pudo reservar la
  issue: no la bloquea y la deja 6 h al final de la cola. **130**, la pararon.

## Con el timer

`scripts/factory`, del mismo repo, hace esto solo cada 15 minutos: lanza lo que
lleve `factory:ready` en los repos de `~/.config/exo-factory/repos` y, si no hay
cola, clasifica issues. Lee su `--help`. Si el timer está puesto:

- `factory estado` es el punto de partida: qué se puede mergear, qué preguntas
  esperan respuesta, qué se propone firmar y qué está averiado. También cuántos
  de los últimos 20 PR decididos se mergearon tal cual: poner la rama al día con
  la principal no cuenta como retoque.
- Lo que hizo cada tick, con los avisos del despachador:
  `journalctl --user -t factory`. Con `-u exo-factory.service` esos avisos no salen.
- `factory firmar` es la firma de entrada del usuario: prepárale la lista, no la
  ejecutes sin su sí. El triaje solo propone.
- `factory opciones <owner/repo> <n>` es su otra firma: para una `decision` a
  la que el triaje le ve dos o tres opciones construibles. La issue pasa a
  `factory:options` y la fábrica construye un PR en borrador por opción, una por
  tick, cada una con su presupuesto entero; con todas deja una tabla en la issue
  con lo que midió el script. Tampoco la ejecutes sin su sí.
- Antes de lanzar tú una tanda a mano, `factory parar <motivo>`; al acabar,
  `factory seguir`. Si no, el timer se cuela entre dos issues.

## Cuando vuelve

- **Tests nuevos contra el código viejo**: cópialos sobre la principal sin el
  arreglo; tienen que fallar.
- **Sin PR** (`factory:blocked`, `factory:resolved`): el informe del agente está
  en el comentario de la issue, salvo que lo parase la búsqueda de secretos;
  entonces, en `.result` de `resultado.json`. `factory:resolved` es lo que cree
  el agente: compruébalo antes de cerrar nada.
- **Borradores de opciones** (`factory/issue-N-opt-<id>`, en «Para decidir»):
  no entran en ninguna tanda de merge. Decidir es mergear uno, y lo hace el
  usuario; al cerrarse la issue la fábrica cierra los demás. Las columnas de la
  tabla son hechos; la renuncia es lo que dijo el triaje.
- **Bloqueada con el trabajo hecho**: si no pudo subir la rama o abrir el PR tras
  tres intentos, el comentario trae la orden para terminar a mano, sin
  reconstruir. Volver a firmarla no sirve si la rama ya está subida.
- **Repo Android**: el agente no usa emulador ni dispositivo. Mira las capturas
  que lista el PR y prueba tú lo que dice que falta por ver.
- **No mergees con la auditoría a medias**, aunque su primer veredicto sea bueno.
- **Lo que el agente vio de paso** está en «Fuera de alcance» del PR o en
  `.result`, también en las bloqueadas: él no puede abrir issues.

## Balance

Contra lo que escribiste antes: mergeadas sin tocar, con retoques, bien
bloqueadas, falladas, e issues cerradas contra abiertas. Un PR retocado no
cuenta como «sin tocar» y un bloqueo correcto va aparte.
