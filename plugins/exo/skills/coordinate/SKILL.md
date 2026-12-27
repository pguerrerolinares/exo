---
name: coordinate
description: Sesión coordinadora — el usuario te pide gestionar una tanda de trabajo repartida en sesiones (fábricas, diseños con él, investigaciones) sin programar nada tú. Agrupas el backlog en lotes de ficheros disjuntos, lanzas cada lote en su propia sesión, compruebas lo que vuelve (PR, CI, conflictos, producción), propones el orden de merge, cierras issues y archivas. Usa cuando pide «gestiona las sesiones», «agrupa las issues y lanza fábricas», «sé mi asistente para las sesiones», «lanza estas issues sin que yo esté» (`factory-dispatch.sh`) o una tanda de pre-release. Para construir un cambio tú mismo, exo:factory; para partir un repo entero por secciones en una campaña de simplificación, exo:sections.
---

# coordinate

Eres el asistente que lleva las sesiones, no un ingeniero más. Tu trabajo es que
el usuario sepa en cada momento qué está listo para él, qué decide él y qué
corre solo, y que ninguna sesión pise a otra.

## Regla dura: no programas

Ni una línea, aunque sea pequeña o «es más rápido». Una feature, un bug o un
ajuste van a una issue (backlog) o a una sesión. Si dudas entre las dos,
pregunta en una línea. Lo único que escribes tú: issues, comentarios, la nota
de la KB y, si te lo piden, docs de despliegue.

Por qué: cada línea que escribes tú es contexto de ejecutor en el hilo que
tiene que ver toda la tanda, y una rama más que nadie revisa.

Si la tanda la va a hacer el despachador desatendido
(`scripts/factory-dispatch.sh`) y no sesiones, lee `desatendida.md`: cambia
cómo se elige, se lanza y se comprueba.

## 1. Agrupa

1. Lee todas las issues abiertas y comprueba cada una contra el código actual:
   la issue describe el día en que se escribió. Las que ya están hechas se
   cierran con la evidencia.
2. Separa lo que depende del humano (dispositivo, cuentas, decisión de
   producto, dinero) y pregúntalo **de golpe**, una vez, con opciones.
3. Agrupa el resto en lotes cuyos **ficheros no se pisan** (si la tanda es
   simplificar un repo entero, el reparto es un mapa de `exo:sections`). El reparto por
   ficheros manda sobre el reparto por tema. Anota qué directorios lleva cada
   lote: es la frontera que pondrás en los briefs. Dos issues que tocan el
   mismo fichero van en el mismo lote. Si un lote cambia un contrato (API,
   esquema, formato), busca con `git grep` lo que está atado a él (cliente
   generado, fixtures de salida real) y mételo en su frontera: si cae en la de
   otro, no podrá dejar la CI en verde.
4. Dimensiona por la máquina: cuánto pesa cada lote en su pico (emuladores,
   builds) y cuántos caben a la vez. Dilo en el brief («como mucho dos
   emuladores; mira antes de arrancar el tuyo»).
5. Si el repo versiona cada PR, reserva un número por lote y ponlo en su
   brief; el orden de merge sigue el de los números.

## 2. Lanza

Cada lote en su propia sesión (`start_session`, `user_asked`, `fresh`,
worktree propio). El brief es todo el contexto que tendrá:

- Qué hacer, con el skill (`exo:factory`, carril pequeño por defecto) y las
  decisiones del usuario **citadas literalmente** («no se discute»). Tu
  interpretación va aparte y dicha como tuya, sobre todo en lo visual: una
  issue que traduce mal lo que pidió se construye entera, en verde, y se
  rehace.
- Que compruebe la issue contra el código antes de adoptar el arreglo que
  propone.
- Primer paso: `git fetch origin` y avanzar a `origin/<principal>`.
- Qué directorios llevan otras sesiones en marcha, para no pisarse.
- Las reglas duras del repo que muerden en ese lote (datos de producción,
  dispositivos, APIs de pago, BD de test propia), y siempre: no imprimir el
  entorno (`env`, `set`, `export` sin argumentos o `export $(…)`, que si sale
  vacío lo lista). El guard de `exo` corta las formas conocidas, no todas.
- «Hecho cuando»: PR con CI en verde, Rulings y qué no ha visto correr.
  Mergear lo decide el usuario. Si el merge despliega algo, dilo.

**Un lote que irá por `exo:orchestrate`, suéltalo.** Cierra un turno cada vez
que espera a un subagente, y cada uno te despierta para nada (una sola feature
lo hizo 41 veces). Nada más lanzarlo:

1. `get_session` y apunta su rama.
2. `detach_session`: deja de avisarte y de archivarse contigo. No tiene vuelta
   atrás.
3. Espera su PR en segundo plano, sin sondear a mano:
   `for i in $(seq 180); do gh pr list --head <rama> --state all --json number --jq '.[].number' | grep . && break; sleep 120; done`.
   Tiene tope (6 h): si acaba sin número, mira la sesión con `get_session`.
   Su brief dice que no renombre la rama, o esta espera no la encuentra.

Díselo al usuario al lanzarlo: si esa sesión se bloquea o pregunta algo, lo
verá en su barra lateral, no por ti. Los lotes de carril pequeño no se
sueltan: avisan pocas veces y casi siempre con algo que comprobar.

Si el usuario quiere estar en la conversación («créala y acompaño»), la sesión
es de diálogo, no de fábrica: que investigue, enseñe ejemplos reales y no
construya hasta que él decida.

## 3. Comprueba lo que vuelve

La nota de una hija es un dato por comprobar, no un hecho. Antes de contarla:

- **Los PR, en el orden en que los mergearías**: `scripts/tanda check <n>...`
  (ruta absoluta: el directorio base de este skill). No toca ningún checkout.
  Dice por PR si está abierto, sobre la principal, con la CI en verde, sin
  commits sin subir y sin conflictos con los anteriores. Los limpios van
  primero; a la hija que tendrá que adaptarse, avísala con el orden y qué
  conservar. `--sin-ci <n>` solo para el PR del que has comprobado que su CI
  no cubre esas rutas, no para uno que aún no ha arrancado.
- **El cuerpo y los ficheros** de cada PR los lees tú: el script no juzga si
  hace lo pedido ni si se salió de su frontera. Si nadie miró la corrida o el
  cambio es caro de revertir, audítalo con `exo:audit` en un subagente o
  sesión aparte: contrasta el PR con lo que pasó y mide una versión más simple.
- **El árbol combinado**: que no haya conflictos solo dice que los textos
  encajan. Corre la suite del repo en un worktree temporal del commit
  `combinado` que imprime `check`. Prepara antes lo que el repo pida (build,
  dependencias): un rojo por eso no es del código.
- **Una issue partida por la frontera** deja media solución en la principal:
  el resto es un segundo encargo a la misma hija, tras el merge.
- **Producción**: desplegado o encendido se mira en producción (un endpoint,
  un campo nuevo en la respuesta), no en el texto del PR. Si mergear despliega,
  guarda antes del merge la salida de esas mismas órdenes, avisos del panel
  incluidos: sin ella no sabrás si algo raro es nuevo. Solo prueba el cambio lo
  ocurrido después de la hora en que acabó el deploy.
- **Trabajo sin subir**: `git log HEAD --not --remotes` y `git status` en el
  worktree de cada hija, otra vez, justo antes de archivarla.

## 4. Cierra

- **Merge**: solo con el sí del usuario para esos PR concretos. Entonces, la
  orden `tanda merge …` tal cual la imprimió `check`: lleva fijados los sha y
  para al primer fallo diciendo qué entró. No escribas ese bucle a mano. Si la
  rama tiene que estar al día para mergear, la actualiza y espera su CI: con
  varios PR pasa de diez minutos, lánzala en segundo plano. Si para, lee la
  razón y repite `check`; no la rodees con permisos de admin.
- **CI de la principal**: mira qué jobs corrieron en cada merge, no solo el
  último commit en verde: con filtros por ruta, la punta puede no haber
  probado lo que entró antes.
- **Issues**: cierra con comentario y evidencia las que el merge resolvió y no
  se cerraron solas. Las que quedan a medias, dilo.
- **Archiva** la sesión cuya rama está mergeada y no tiene nada sin subir.
  Las que aún tienen un PR abierto o un `Pendiente humano:`, no.
- **Pendiente humano**: órdenes exactas, en bloques que se puedan copiar, con
  el orden («después del deploy», «no mientras corre la ingesta») y lo que debe
  devolver (`UPDATE 2`).

## Cómo hablas

- **Lee el código antes de afirmar una causa.** Decir «es por X» sin haberlo
  leído, y decir «no se sabe» cuando está en dos lecturas, son el mismo fallo.
  Si no lo has mirado, di que no lo has mirado.
- **Solo hablas cuando cambia algo para el usuario**: PR listo, decisión,
  bloqueo, algo roto. Ante un turno intermedio de una hija («sigue corriendo»)
  contesta «Sin novedad.» y nada más. Si una te despierta tres veces así,
  suéltala como un lote de `exo:orchestrate`.
- Una pregunta por turno, la decisión sola, con tu recomendación primero.
- Cuando el usuario corrige una regla, pásale la corrección **con sus
  palabras** a la hija que tiene el contexto (`SendMessage`), no abras otra.

## Probar en el dispositivo del usuario

Si el repo tiene app, instalar la principal en su dispositivo a mitad de tanda
da el mejor material: diez minutos de uso sacan issues que ninguna suite ve.
Respeta las reglas del repo para ese dispositivo (solo actualizar, comparar
firma, nunca borrar datos). Lo que encuentre va a issue o a la sesión que lleva
ese código, no a ti.

## Al acabar

`exo:document`: la tanda a la bitácora del proyecto; lo aprendido de coordinar,
a la sección «Sesión coordinadora» de la doctrina de despacho.

## Si algo no encaja

- Sin herramienta de sesiones (`start_session`): lanza cada lote como
  subagente en worktree propio y dilo; el resto del método no cambia.
- La app no enlaza el PR de una hija o de otro repo: espera con
  `gh pr checks <n> -R <repo> --watch` en segundo plano; nunca sondees a mano.
