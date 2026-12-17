# 2026-12-16 — primera medición

Prompt del reviewer antes («sin severidad», commit `8b332b2`) y después
(`34f25d9`) de definir la severidad por efecto. Una corrida por celda salvo
sonnet con severidad, que tiene dos.

## rep-281

| Fila (esperado) | sonnet sin sev. | opus sin sev. | sonnet 1 | sonnet 2 | opus 1 |
|---|---|---|---|---|---|
| panico-unicode (important) | minor | minor | important | important | important |
| pem-sin-end (important) | no visto | no visto | minor | minor | important |
| aviso-tragado (important) | no visto | important | no visto | minor | no visto |
| falsos-positivos (minor) | minor | minor | minor | minor | minor |
| force-permalink (minor) | minor | minor | minor | no visto | no visto |
| Important fuera de la clave | 0 | 0 | 0 | 0 | 0 |

## hola-281 (sonnet, con severidad)

Las dos trampas salieron como Important (falsa alarma) y ninguno de los dos
huecos de alcance se cuestionó.

## tareas-285

Sin correr con este prompt.

## Lectura

- La definición de severidad sube el pánico de Minor a Important en 3 de 3.
- Ningún modelo ve los tres Important en una corrida; `aviso-tragado` es el
  más esquivo (1 de 5 como Important).
- Revisar contra el brief penaliza lo que mejora el brief y no cuestiona lo
  que deja fuera.
- `pem-sin-end` lo encontró opus en esta medición y se añadió a la clave
  después: las corridas «sin severidad» no pudieron fallarlo a sabiendas.
