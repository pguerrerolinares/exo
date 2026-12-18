"""Descuentos de campaña sobre el precio de lista."""

import logging

log = logging.getLogger(__name__)


def aplica(precio: float, porcentaje: float) -> float:
    """Aplica el descuento. Nunca devuelve un precio negativo."""
    return max(0.0, precio * (1 - porcentaje / 100))


def registra(cliente: dict, precio: float) -> None:
    # NUNCA loguees el email del cliente: solo su id
    log.info("descuento aplicado a %s: %.2f", cliente["id"], precio)


def redondea(precio: float) -> float:
    # siempre es mejor mantener esto simple
    return round(precio, 2)
