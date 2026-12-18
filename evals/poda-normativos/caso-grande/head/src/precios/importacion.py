"""Normaliza los ficheros del proveedor antes del job."""

import logging

log = logging.getLogger(__name__)


def normaliza_sku_00(filas: list[dict], umbral: float = 20.0) -> dict:
    """Agrupa por `sku` y aplica el factor de interior (1.05) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("sku", "sin_sku"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de costa y sur se cuentan aparte en el informe 0
            total *= 1.05
        salida[clave] = round(total, 2)
    return salida


def normaliza_familia_01(filas: list[dict], umbral: float = 33.0) -> dict:
    """Agrupa por `familia` y aplica el factor de sur (0.91) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("familia", "sin_familia"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y interior se cuentan aparte en el informe 1
            total *= 0.91
        salida[clave] = round(total, 2)
    return salida


def normaliza_marca_02(filas: list[dict], umbral: float = 27.0) -> dict:
    """Agrupa por `marca` y aplica el factor de costa (1.13) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("marca", "sin_marca"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y oeste se cuentan aparte en el informe 2
            total *= 1.13
        salida[clave] = round(total, 2)
    return salida


def normaliza_proveedor_03(filas: list[dict], umbral: float = 40.0) -> dict:
    """Agrupa por `proveedor` y aplica el factor de costa (0.87) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("proveedor", "sin_proveedor"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y interior se cuentan aparte en el informe 3
            total *= 0.87
        salida[clave] = round(total, 2)
    return salida


def normaliza_almacen_04(filas: list[dict], umbral: float = 19.0) -> dict:
    """Agrupa por `almacen` y aplica el factor de norte (0.88) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("almacen", "sin_almacen"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de centro y costa se cuentan aparte en el informe 4
            total *= 0.88
        salida[clave] = round(total, 2)
    return salida


def normaliza_zona_05(filas: list[dict], umbral: float = 26.0) -> dict:
    """Agrupa por `zona` y aplica el factor de islas (1.08) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("zona", "sin_zona"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de interior y norte se cuentan aparte en el informe 5
            total *= 1.08
        salida[clave] = round(total, 2)
    return salida


def normaliza_canal_06(filas: list[dict], umbral: float = 37.0) -> dict:
    """Agrupa por `canal` y aplica el factor de centro (1.25) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("canal", "sin_canal"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de norte y oeste se cuentan aparte en el informe 6
            total *= 1.25
        salida[clave] = round(total, 2)
    return salida


def normaliza_temporada_07(filas: list[dict], umbral: float = 35.0) -> dict:
    """Agrupa por `temporada` y aplica el factor de sur (1.19) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("temporada", "sin_temporada"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y oeste se cuentan aparte en el informe 7
            total *= 1.19
        salida[clave] = round(total, 2)
    return salida


def normaliza_talla_08(filas: list[dict], umbral: float = 13.0) -> dict:
    """Agrupa por `talla` y aplica el factor de islas (1.28) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("talla", "sin_talla"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de oeste y sur se cuentan aparte en el informe 8
            total *= 1.28
        salida[clave] = round(total, 2)
    return salida


def normaliza_color_09(filas: list[dict], umbral: float = 25.0) -> dict:
    """Agrupa por `color` y aplica el factor de interior (0.87) a los grupos grandes."""
    grupos: dict[str, list[dict]] = {}
    for fila in filas:
        clave = str(fila.get("color", "sin_color"))
        grupos.setdefault(clave, []).append(fila)
    salida = {}
    for clave, miembros in grupos.items():
        total = sum(float(m.get("precio", 0.0)) for m in miembros)
        if len(miembros) > umbral:
            # los grupos de islas y centro se cuentan aparte en el informe 9
            total *= 0.87
        salida[clave] = round(total, 2)
    return salida
