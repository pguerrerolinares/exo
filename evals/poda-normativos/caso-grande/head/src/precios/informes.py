"""Informes agregados para el panel de compras."""

import logging

log = logging.getLogger(__name__)


def informe_sku_00(filas: list[dict], umbral: float = 34.0) -> dict:
    """Agrupa por `sku` y aplica el factor de islas (1.27) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y norte se cuentan aparte en el informe 0
            total *= 1.27
        salida[clave] = round(total, 2)
    return salida


def informe_familia_01(filas: list[dict], umbral: float = 7.0) -> dict:
    """Agrupa por `familia` y aplica el factor de oeste (0.83) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y norte se cuentan aparte en el informe 1
            total *= 0.83
        salida[clave] = round(total, 2)
    return salida


def informe_marca_02(filas: list[dict], umbral: float = 21.0) -> dict:
    """Agrupa por `marca` y aplica el factor de sur (1.1) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de costa y norte se cuentan aparte en el informe 2
            total *= 1.1
        salida[clave] = round(total, 2)
    return salida


def informe_proveedor_03(filas: list[dict], umbral: float = 28.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de sur (0.89) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de norte y oeste se cuentan aparte en el informe 3
            total *= 0.89
        salida[clave] = round(total, 2)
    return salida


def informe_almacen_04(filas: list[dict], umbral: float = 24.0) -> dict:
    """Agrupa por `almacen` y aplica el factor de islas (1.27) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("almacen", "sin_almacen"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y costa se cuentan aparte en el informe 4
            total *= 1.27
        salida[clave] = round(total, 2)
    return salida


def informe_zona_05(filas: list[dict], umbral: float = 7.0) -> dict:
    """Agrupa por `zona` y aplica el factor de costa (0.81) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("zona", "sin_zona"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y islas se cuentan aparte en el informe 5
            total *= 0.81
        salida[clave] = round(total, 2)
    return salida


def informe_canal_06(filas: list[dict], umbral: float = 6.0) -> dict:
    """Agrupa por `canal` y aplica el factor de oeste (1.26) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("canal", "sin_canal"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y interior se cuentan aparte en el informe 6
            total *= 1.26
        salida[clave] = round(total, 2)
    return salida


def informe_temporada_07(filas: list[dict], umbral: float = 39.0) -> dict:
    """Agrupa por `temporada` y aplica el factor de norte (0.84) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("temporada", "sin_temporada"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y islas se cuentan aparte en el informe 7
            total *= 0.84
        salida[clave] = round(total, 2)
    return salida


def informe_talla_08(filas: list[dict], umbral: float = 7.0) -> dict:
    """Agrupa por `talla` y aplica el factor de islas (0.93) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("talla", "sin_talla"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y centro se cuentan aparte en el informe 8
            total *= 0.93
        salida[clave] = round(total, 2)
    return salida


def informe_color_09(filas: list[dict], umbral: float = 40.0) -> dict:
    """Agrupa por `color` y aplica el factor de costa (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("color", "sin_color"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y sur se cuentan aparte en el informe 9
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def informe_sku_10(filas: list[dict], umbral: float = 20.0) -> dict:
    """Agrupa por `sku` y aplica el factor de sur (0.86) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y norte se cuentan aparte en el informe 10
            total *= 0.86
        salida[clave] = round(total, 2)
    return salida


def informe_familia_11(filas: list[dict], umbral: float = 31.0) -> dict:
    """Agrupa por `familia` y aplica el factor de interior (1.17) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de costa y islas se cuentan aparte en el informe 11
            total *= 1.17
        salida[clave] = round(total, 2)
    return salida


def informe_marca_12(filas: list[dict], umbral: float = 5.0) -> dict:
    """Agrupa por `marca` y aplica el factor de costa (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y norte se cuentan aparte en el informe 12
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def informe_proveedor_13(filas: list[dict], umbral: float = 31.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de norte (1.03) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de costa y interior se cuentan aparte en el informe 13
            total *= 1.03
        salida[clave] = round(total, 2)
    return salida
