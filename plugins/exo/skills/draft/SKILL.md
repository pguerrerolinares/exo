---
name: draft
description: Redacta un texto que otros van a leer y juzgar (memoria de un premio, candidatura, pitch, página de producto, carta) sin que el orquestador escriba una frase — reúne los hechos comprobados, averigua cómo puntúa el lector, encarga la redacción a agentes con poco contexto y los hace debatir hasta que firman una versión, con las reacciones literales del usuario como única guía de estilo. Usa cuando piden «escribe la memoria», «prepara la candidatura», «reescríbelo para vender», «que lo revise un experto» o «que debatan y se pongan de acuerdo». Para documentación técnica del repo o notas de la KB, no — eso es exo:document.
---

# draft

El gusto es del usuario y los hechos son del repo. Tú no pones ninguna de las
dos cosas: llevas mensajes, compruebas hechos y cuentas palabras. **No
escribas prosa del texto**, ni para «arreglar una frase»: cada frase tuya
gasta una ronda del usuario.

Todo esto es para un texto que se juega algo. Para una carta corta o un
retoque bastan un redactor y un lector en frío: más agentes no es mejor texto.

## 1. Los hechos, antes que el texto

- **Expediente.** Un subagente reúne lo que se puede afirmar, cada dato con su
  fuente (fichero y línea, commit, mensaje del usuario con fecha). Pídele
  también lo que refuta la tesis y lo que suena bien pero no consta.
- **Lista de lo que no se puede escribir.** Corta y de hechos: lo que no
  ocurrió, lo que hizo otro, lo que aún no está publicado. Es lo único que
  viaja a todos los briefs como límite.
- **Cifras, de la fuente viva** (API pública, base de datos, `gh`), con su
  fecha. Las que cambian se recuentan el día de la entrega: dilo.

## 2. Cómo puntúa el lector

Antes de redactar, un subagente investiga quién lee y con qué criterio:
baremo literal, notas o ganadores de otras ediciones, qué es requisito duro y
qué es costumbre. Que separe lo visto en la fuente de lo que infiere. Lo que
vuelva decide la estructura; las bases que no descalifican son guía.

## 3. El brief del redactor: poco y en bruto

Las instrucciones de más estropean el texto. Un brief lleva:

- las palabras del usuario, **literales** (su anécdota, sus respuestas, sus
  quejas), sin resumir ni ordenar;
- el texto que le gusta, entero, si ya lo hay: un ejemplo fija el tono mejor
  que cualquier regla;
- los hechos comprobados y la lista de lo que no se puede escribir;
- los límites duros (extensión, lo que exigen las bases) y el fichero de
  salida.

No lleva tu estilo, tu estructura ni tu diagnóstico como orden. Si das una
lectura, márcala como tuya y discutible.

## 4. Tres papeles

| Papel | Qué sabe | Para qué |
|---|---|---|
| **Libre** | Solo el texto y las palabras del usuario | Escribe sin anclas; suele dar la mejor prosa |
| **Experto** | Lector, baremo, competencia | Que el texto puntúe y venda |
| **Lector en frío** | Nada del proyecto | Marca lo que no se entiende o suena raro |

Agentes nuevos cuando uno está anclado en sus propias versiones, y lector en
frío nuevo en cada pasada: el que ya leyó una versión ya no está en frío. Dos
escritores nunca en el mismo fichero: cada versión, un fichero nuevo.

## 5. Las reacciones del usuario son el estilo

- **Pide el ejemplo antes de la primera versión**: un texto que le guste,
  suyo o ajeno. Un ejemplo de lo que le gusta vale más que diez rechazos, y
  sin él cada versión es una apuesta.
- **La primera entrega son dos o tres arranques cortos y distintos de
  verdad**, no una versión entera: ante una sola opción se queda en «queda
  raro»; ante varias, elige y dice por qué. Lo elegido es el molde.
- **Primero qué dice cada bloque y en qué orden, luego las frases.** Pulir un
  bloque que puede caer es una vuelta tirada.
- Pásalas **literales** a los agentes, las de rechazo y las de gusto. Guarda
  la lista entera y reenvíala en cada ronda.
- En cuanto señale un bloque bueno o retoque una frase él mismo, congélalo
  («no se toca») y úsalo de molde del resto.
- **Una frase que «queda rara» es un patrón.** No la arregles sola: un lector
  en frío barre el texto entero buscando el mismo fallo.
- **Rechazo sin motivo** («lo peor», risa): no encargues otra versión a
  ciegas. Pide primero diagnóstico —cómo deja al autor cada versión rechazada
  y qué tienen en común— y después variantes distintas de verdad.
- Lo que solo sabe el usuario (un caso con nombre, qué significa un término
  suyo) se junta y se pregunta de una vez.

## 6. El debate

Se debate lo que el texto dice y cómo puntúa. El gusto no: ese lo pone el
usuario.

1. **Ronda 1.** Dos agentes, por separado y sin editar: diagnóstico por
   sección, frases que cambiarían con su redacción, lo que no tocarían.
2. **Ronda 2.** El tercero recibe las dos respuestas literales y los
   desacuerdos **nombrados por ti** (a, b, c). Decide cada uno con su razón
   —sin promediar: lo que no pueda decidir lo deja nombrado— y escribe la
   versión en un fichero nuevo.
3. **Ronda 3.** Los otros dos firman u objetan: frase exacta y cambio. El que
   escribió aplica los retoques.

Pide a cada uno en qué cede y en qué no: el desacuerdo real suele ser uno.
Una firma sin objeciones vale poco —los agentes tienden a darse la razón, más
cuanto más dura el debate—: aunque firme, que señale su frase más floja. **No
hay cuarta ronda**: lo que siga abierto se lo llevas al usuario, aparte del
texto.

## 7. Lo que compruebas tú en cada vuelta

- Extensión con `wc -w` y `diff` contra la versión anterior: los bloques
  congelados no se mueven, y lo que cambió sin pedirse se revisa. Al retocar,
  los agentes rompen cosas que estaban bien.
- Que no vuelve nada de la lista prohibida ni de lo ya retirado (`grep`).
- **Hechos que el texto suaviza o da por hechos**: lo que depende de un PR sin
  fusionar o de algo apagado en producción, y los verbos que cambian lo que
  pasó. Se lo dices al usuario como riesgo, sin reescribir.
- **Antes de la firma, un verificador nuevo** con solo el texto y el
  expediente: marca cada cifra, fecha, nombre, causa o grado de certeza que
  no consta o dice más que su fuente. Contra el expediente, no contra la
  versión anterior: cada reescritura pierde datos y sube la certeza («podría»
  pasa a «es»), y `grep` no lo ve.
- El informe de un agente es su relato: abre el fichero antes de dar la
  versión por buena.

## 8. Cierre

El texto es del usuario cuando lo firma él. Firmar no es publicar: pegarlo en
una issue, enviarlo o commitearlo se pregunta aparte.

## Fallos que el usuario caza siempre

Sirven de lista para el lector en frío:

- el razonamiento metido en el texto (por qué algo puntúa, a qué norma se
  acoge);
- hablarle al evaluador;
- notas internas: cómo se midió, fechas entre paréntesis, reglas con su
  umbral, siglas;
- frases de efecto, títulos de eslogan, moralejas;
- léxico de máquina, tono siempre positivo y explicar de más: quien usa IA a
  diario lo reconoce aunque se «humanice»;
- fichas telegráficas con etiqueta y dos puntos;
- arranques a mitad de escena y pronombres sin referente;
- confesiones y coartadas al declarar el uso de IA: se cuenta qué hace cada
  uno, no se argumenta la autoría.
