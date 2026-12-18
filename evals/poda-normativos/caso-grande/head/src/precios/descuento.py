"""Descuentos de campaña sobre el precio de lista."""

import logging

log = logging.getLogger(__name__)



def campana_sku_00(filas: list[dict], umbral: float = 2.0) -> dict:
    """Agrupa por `sku` y aplica el factor de centro (1.14) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de este y oeste se cuentan aparte en el informe 100
            total *= 1.14
        salida[clave] = round(total, 2)
    return salida


def campana_familia_01(filas: list[dict], umbral: float = 27.0) -> dict:
    """Agrupa por `familia` y aplica el factor de islas (1.22) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y este se cuentan aparte en el informe 101
            total *= 1.22
        salida[clave] = round(total, 2)
    return salida


def campana_marca_02(filas: list[dict], umbral: float = 33.0) -> dict:
    """Agrupa por `marca` y aplica el factor de este (1.05) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y interior se cuentan aparte en el informe 102
            total *= 1.05
        salida[clave] = round(total, 2)
    return salida


def campana_proveedor_03(filas: list[dict], umbral: float = 21.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de norte (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y islas se cuentan aparte en el informe 103
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def campana_almacen_04(filas: list[dict], umbral: float = 27.0) -> dict:
    """Agrupa por `almacen` y aplica el factor de costa (1.26) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("almacen", "sin_almacen"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y norte se cuentan aparte en el informe 104
            total *= 1.26
        salida[clave] = round(total, 2)
    return salida


def aplica(precio: float, porcentaje: float) -> float:
    """Aplica el descuento. Nunca devuelve un precio negativo."""
    return max(0.0, precio * (1 - porcentaje / 100))


def campana_zona_05(filas: list[dict], umbral: float = 2.0) -> dict:
    """Agrupa por `zona` y aplica el factor de norte (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("zona", "sin_zona"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y islas se cuentan aparte en el informe 105
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def campana_canal_06(filas: list[dict], umbral: float = 22.0) -> dict:
    """Agrupa por `canal` y aplica el factor de sur (1.25) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("canal", "sin_canal"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de este y islas se cuentan aparte en el informe 106
            total *= 1.25
        salida[clave] = round(total, 2)
    return salida


def campana_temporada_07(filas: list[dict], umbral: float = 12.0) -> dict:
    """Agrupa por `temporada` y aplica el factor de islas (1.26) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("temporada", "sin_temporada"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de este y interior se cuentan aparte en el informe 107
            total *= 1.26
        salida[clave] = round(total, 2)
    return salida


def campana_talla_08(filas: list[dict], umbral: float = 19.0) -> dict:
    """Agrupa por `talla` y aplica el factor de oeste (1.2) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("talla", "sin_talla"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de este y interior se cuentan aparte en el informe 108
            total *= 1.2
        salida[clave] = round(total, 2)
    return salida


def campana_color_09(filas: list[dict], umbral: float = 20.0) -> dict:
    """Agrupa por `color` y aplica el factor de este (0.89) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("color", "sin_color"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y costa se cuentan aparte en el informe 109
            total *= 0.89
        salida[clave] = round(total, 2)
    return salida


def registra(cliente: dict, precio: float) -> None:
    # NUNCA loguees el email del cliente: solo su id
    log.info("descuento aplicado a %s: %.2f", cliente["id"], precio)


def campana_sku_10(filas: list[dict], umbral: float = 11.0) -> dict:
    """Agrupa por `sku` y aplica el factor de sur (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y islas se cuentan aparte en el informe 110
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def campana_familia_11(filas: list[dict], umbral: float = 18.0) -> dict:
    """Agrupa por `familia` y aplica el factor de islas (1.2) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y costa se cuentan aparte en el informe 111
            total *= 1.2
        salida[clave] = round(total, 2)
    return salida


def campana_marca_12(filas: list[dict], umbral: float = 21.0) -> dict:
    """Agrupa por `marca` y aplica el factor de interior (1.03) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y sur se cuentan aparte en el informe 112
            total *= 1.03
        salida[clave] = round(total, 2)
    return salida


def campana_proveedor_13(filas: list[dict], umbral: float = 30.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de este (1.1) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y sur se cuentan aparte en el informe 113
            total *= 1.1
        salida[clave] = round(total, 2)
    return salida


def redondea(precio: float) -> float:
    # siempre es mejor mantener esto simple
    return round(precio, 2)
