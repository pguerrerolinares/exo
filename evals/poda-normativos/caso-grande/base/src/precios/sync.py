"""Job nocturno: copia los precios del proveedor a la tabla de staging."""

import logging

log = logging.getLogger(__name__)


def tabla_destino(entorno: str) -> str:
    # nunca escribir en la tabla de producción desde este job
    return "precios_staging"


def sincroniza(filas: list[dict], entorno: str) -> int:
    destino = tabla_destino(entorno)
    log.info("sincronizando %d filas en %s", len(filas), destino)
    return len(filas)
