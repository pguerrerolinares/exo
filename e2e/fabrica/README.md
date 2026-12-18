# e2e/fabrica

E2E de memauto-v1 (captura automática de sesiones) con el binario compilado, `HOME`,
`EXO_STATE_DIR` y `EXO_CONFIG` temporales y payloads de hook por stdin. No usa `claude -p`.

- `memauto-v1.sh`: recorre cinco sesiones (sin SessionEnd, con SessionEnd, documentada a mano,
  solo lectura) y comprueba bandeja, commits de la KB, `exo captura tasa` y que todo hook salga con 0.
  Última línea: `MEMAUTO E2E OK`.
- `memauto-v1-mutante.sh`: aplica `mutantes/sin-ociosidad.patch` (el barrendero ignora los borradores
  no cerrados), recompila en un `CARGO_TARGET_DIR` aparte y exige que el e2e falle en el paso A.
  Revierte el parche siempre. Última línea: `MUTANTE CAZADO`.
- `congelados.sh .fabrica/plan-<versión>.json`: ningún fichero de `congelados` del plan difiere del commit que
  añadió el plan, lo haya cambiado un arreglo o lo haya traído una mezcla, y la rama no lleva mezclado nada de
  fuera de la versión. Se corre antes de commitear un arreglo. Última línea: `CONGELADOS INTACTOS` (0) o
  `CONGELADOS TOCADOS: N` (1). Su test: `scripts/test-congelados.sh`.
- `payloads/`: JSON del harness con marcadores `__SID__`, `__CWD__`, `__KB__`, `__TMP__`, `__NOTA__`,
  `__MENSAJE__` que el script sustituye.

Variables: `EXO_E2E_BIN` (otro binario), `EXO_E2E_OFFLINE=1` (cargo `--offline` y modelo de embeddings
desde `~/.cache/huggingface`). Sin offline, si `exo init` no baja el modelo reutiliza esa caché y lo dice.
`exo init` tarda ~30 s (indexa con embeddings): es el grueso del tiempo.
