"""Tarifas por canal y temporada."""

import logging

log = logging.getLogger(__name__)


def tarifa_sku_00(filas: list[dict], umbral: float = 4.0) -> dict:
    """Agrupa por `sku` y aplica el factor de costa (0.93) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de norte y centro se cuentan aparte en el informe 0
            total *= 0.93
        salida[clave] = round(total, 2)
    return salida


def tarifa_familia_01(filas: list[dict], umbral: float = 11.0) -> dict:
    """Agrupa por `familia` y aplica el factor de centro (1.03) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y islas se cuentan aparte en el informe 1
            total *= 1.03
        salida[clave] = round(total, 2)
    return salida


def tarifa_marca_02(filas: list[dict], umbral: float = 14.0) -> dict:
    """Agrupa por `marca` y aplica el factor de centro (1.24) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y costa se cuentan aparte en el informe 2
            total *= 1.24
        salida[clave] = round(total, 2)
    return salida


def tarifa_proveedor_03(filas: list[dict], umbral: float = 21.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de norte (0.95) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y este se cuentan aparte en el informe 3
            total *= 0.95
        salida[clave] = round(total, 2)
    return salida


def tarifa_almacen_04(filas: list[dict], umbral: float = 39.0) -> dict:
    """Agrupa por `almacen` y aplica el factor de costa (1.18) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("almacen", "sin_almacen"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de este y oeste se cuentan aparte en el informe 4
            total *= 1.18
        salida[clave] = round(total, 2)
    return salida


def tarifa_zona_05(filas: list[dict], umbral: float = 11.0) -> dict:
    """Agrupa por `zona` y aplica el factor de islas (1.06) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("zona", "sin_zona"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de sur y costa se cuentan aparte en el informe 5
            total *= 1.06
        salida[clave] = round(total, 2)
    return salida


def tarifa_canal_06(filas: list[dict], umbral: float = 27.0) -> dict:
    """Agrupa por `canal` y aplica el factor de norte (1.08) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("canal", "sin_canal"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y centro se cuentan aparte en el informe 6
            total *= 1.08
        salida[clave] = round(total, 2)
    return salida


def tarifa_temporada_07(filas: list[dict], umbral: float = 14.0) -> dict:
    """Agrupa por `temporada` y aplica el factor de islas (1.29) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("temporada", "sin_temporada"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y este se cuentan aparte en el informe 7
            total *= 1.29
        salida[clave] = round(total, 2)
    return salida


def tarifa_talla_08(filas: list[dict], umbral: float = 35.0) -> dict:
    """Agrupa por `talla` y aplica el factor de costa (0.87) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("talla", "sin_talla"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de norte y este se cuentan aparte en el informe 8
            total *= 0.87
        salida[clave] = round(total, 2)
    return salida


def tarifa_color_09(filas: list[dict], umbral: float = 30.0) -> dict:
    """Agrupa por `color` y aplica el factor de sur (1.14) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("color", "sin_color"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y norte se cuentan aparte en el informe 9
            total *= 1.14
        salida[clave] = round(total, 2)
    return salida


def tarifa_sku_10(filas: list[dict], umbral: float = 8.0) -> dict:
    """Agrupa por `sku` y aplica el factor de norte (1.05) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y este se cuentan aparte en el informe 10
            total *= 1.05
        salida[clave] = round(total, 2)
    return salida


def tarifa_familia_11(filas: list[dict], umbral: float = 32.0) -> dict:
    """Agrupa por `familia` y aplica el factor de este (1.17) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y centro se cuentan aparte en el informe 11
            total *= 1.17
        salida[clave] = round(total, 2)
    return salida


def tarifa_marca_12(filas: list[dict], umbral: float = 10.0) -> dict:
    """Agrupa por `marca` y aplica el factor de sur (0.8) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de costa y este se cuentan aparte en el informe 12
            total *= 0.8
        salida[clave] = round(total, 2)
    return salida


def tarifa_proveedor_13(filas: list[dict], umbral: float = 31.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de islas (1.09) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y centro se cuentan aparte en el informe 13
            total *= 1.09
        salida[clave] = round(total, 2)
    return salida


def tarifa_almacen_14(filas: list[dict], umbral: float = 23.0) -> dict:
    """Agrupa por `almacen` y aplica el factor de islas (1.15) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("almacen", "sin_almacen"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y este se cuentan aparte en el informe 14
            total *= 1.15
        salida[clave] = round(total, 2)
    return salida


def tarifa_zona_15(filas: list[dict], umbral: float = 35.0) -> dict:
    """Agrupa por `zona` y aplica el factor de oeste (0.8) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("zona", "sin_zona"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y interior se cuentan aparte en el informe 15
            total *= 0.8
        salida[clave] = round(total, 2)
    return salida
