from precios import importacion, informes, tarifas


def test_tarifa_sku_00_agrupa():
    filas = [{"sku": "a", "precio": 1.0}, {"sku": "a", "precio": 2.0}, {"sku": "b", "precio": 4.0}]
    assert tarifas.tarifa_sku_00(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_familia_01_agrupa():
    filas = [{"familia": "a", "precio": 1.0}, {"familia": "a", "precio": 2.0}, {"familia": "b", "precio": 4.0}]
    assert tarifas.tarifa_familia_01(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_marca_02_agrupa():
    filas = [{"marca": "a", "precio": 1.0}, {"marca": "a", "precio": 2.0}, {"marca": "b", "precio": 4.0}]
    assert tarifas.tarifa_marca_02(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_proveedor_03_agrupa():
    filas = [{"proveedor": "a", "precio": 1.0}, {"proveedor": "a", "precio": 2.0}, {"proveedor": "b", "precio": 4.0}]
    assert tarifas.tarifa_proveedor_03(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_almacen_04_agrupa():
    filas = [{"almacen": "a", "precio": 1.0}, {"almacen": "a", "precio": 2.0}, {"almacen": "b", "precio": 4.0}]
    assert tarifas.tarifa_almacen_04(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_zona_05_agrupa():
    filas = [{"zona": "a", "precio": 1.0}, {"zona": "a", "precio": 2.0}, {"zona": "b", "precio": 4.0}]
    assert tarifas.tarifa_zona_05(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_canal_06_agrupa():
    filas = [{"canal": "a", "precio": 1.0}, {"canal": "a", "precio": 2.0}, {"canal": "b", "precio": 4.0}]
    assert tarifas.tarifa_canal_06(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_temporada_07_agrupa():
    filas = [{"temporada": "a", "precio": 1.0}, {"temporada": "a", "precio": 2.0}, {"temporada": "b", "precio": 4.0}]
    assert tarifas.tarifa_temporada_07(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_talla_08_agrupa():
    filas = [{"talla": "a", "precio": 1.0}, {"talla": "a", "precio": 2.0}, {"talla": "b", "precio": 4.0}]
    assert tarifas.tarifa_talla_08(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_color_09_agrupa():
    filas = [{"color": "a", "precio": 1.0}, {"color": "a", "precio": 2.0}, {"color": "b", "precio": 4.0}]
    assert tarifas.tarifa_color_09(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_sku_10_agrupa():
    filas = [{"sku": "a", "precio": 1.0}, {"sku": "a", "precio": 2.0}, {"sku": "b", "precio": 4.0}]
    assert tarifas.tarifa_sku_10(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_familia_11_agrupa():
    filas = [{"familia": "a", "precio": 1.0}, {"familia": "a", "precio": 2.0}, {"familia": "b", "precio": 4.0}]
    assert tarifas.tarifa_familia_11(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_marca_12_agrupa():
    filas = [{"marca": "a", "precio": 1.0}, {"marca": "a", "precio": 2.0}, {"marca": "b", "precio": 4.0}]
    assert tarifas.tarifa_marca_12(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_proveedor_13_agrupa():
    filas = [{"proveedor": "a", "precio": 1.0}, {"proveedor": "a", "precio": 2.0}, {"proveedor": "b", "precio": 4.0}]
    assert tarifas.tarifa_proveedor_13(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_almacen_14_agrupa():
    filas = [{"almacen": "a", "precio": 1.0}, {"almacen": "a", "precio": 2.0}, {"almacen": "b", "precio": 4.0}]
    assert tarifas.tarifa_almacen_14(filas) == {"a": 3.0, "b": 4.0}


def test_tarifa_zona_15_agrupa():
    filas = [{"zona": "a", "precio": 1.0}, {"zona": "a", "precio": 2.0}, {"zona": "b", "precio": 4.0}]
    assert tarifas.tarifa_zona_15(filas) == {"a": 3.0, "b": 4.0}


def test_informe_sku_00_agrupa():
    filas = [{"sku": "a", "precio": 1.0}, {"sku": "a", "precio": 2.0}, {"sku": "b", "precio": 4.0}]
    assert informes.informe_sku_00(filas) == {"a": 3.0, "b": 4.0}


def test_informe_familia_01_agrupa():
    filas = [{"familia": "a", "precio": 1.0}, {"familia": "a", "precio": 2.0}, {"familia": "b", "precio": 4.0}]
    assert informes.informe_familia_01(filas) == {"a": 3.0, "b": 4.0}


def test_informe_marca_02_agrupa():
    filas = [{"marca": "a", "precio": 1.0}, {"marca": "a", "precio": 2.0}, {"marca": "b", "precio": 4.0}]
    assert informes.informe_marca_02(filas) == {"a": 3.0, "b": 4.0}


def test_informe_proveedor_03_agrupa():
    filas = [{"proveedor": "a", "precio": 1.0}, {"proveedor": "a", "precio": 2.0}, {"proveedor": "b", "precio": 4.0}]
    assert informes.informe_proveedor_03(filas) == {"a": 3.0, "b": 4.0}


def test_informe_almacen_04_agrupa():
    filas = [{"almacen": "a", "precio": 1.0}, {"almacen": "a", "precio": 2.0}, {"almacen": "b", "precio": 4.0}]
    assert informes.informe_almacen_04(filas) == {"a": 3.0, "b": 4.0}


def test_informe_zona_05_agrupa():
    filas = [{"zona": "a", "precio": 1.0}, {"zona": "a", "precio": 2.0}, {"zona": "b", "precio": 4.0}]
    assert informes.informe_zona_05(filas) == {"a": 3.0, "b": 4.0}


def test_informe_canal_06_agrupa():
    filas = [{"canal": "a", "precio": 1.0}, {"canal": "a", "precio": 2.0}, {"canal": "b", "precio": 4.0}]
    assert informes.informe_canal_06(filas) == {"a": 3.0, "b": 4.0}


def test_informe_temporada_07_agrupa():
    filas = [{"temporada": "a", "precio": 1.0}, {"temporada": "a", "precio": 2.0}, {"temporada": "b", "precio": 4.0}]
    assert informes.informe_temporada_07(filas) == {"a": 3.0, "b": 4.0}


def test_informe_talla_08_agrupa():
    filas = [{"talla": "a", "precio": 1.0}, {"talla": "a", "precio": 2.0}, {"talla": "b", "precio": 4.0}]
    assert informes.informe_talla_08(filas) == {"a": 3.0, "b": 4.0}


def test_informe_color_09_agrupa():
    filas = [{"color": "a", "precio": 1.0}, {"color": "a", "precio": 2.0}, {"color": "b", "precio": 4.0}]
    assert informes.informe_color_09(filas) == {"a": 3.0, "b": 4.0}


def test_informe_sku_10_agrupa():
    filas = [{"sku": "a", "precio": 1.0}, {"sku": "a", "precio": 2.0}, {"sku": "b", "precio": 4.0}]
    assert informes.informe_sku_10(filas) == {"a": 3.0, "b": 4.0}


def test_informe_familia_11_agrupa():
    filas = [{"familia": "a", "precio": 1.0}, {"familia": "a", "precio": 2.0}, {"familia": "b", "precio": 4.0}]
    assert informes.informe_familia_11(filas) == {"a": 3.0, "b": 4.0}


def test_informe_marca_12_agrupa():
    filas = [{"marca": "a", "precio": 1.0}, {"marca": "a", "precio": 2.0}, {"marca": "b", "precio": 4.0}]
    assert informes.informe_marca_12(filas) == {"a": 3.0, "b": 4.0}


def test_informe_proveedor_13_agrupa():
    filas = [{"proveedor": "a", "precio": 1.0}, {"proveedor": "a", "precio": 2.0}, {"proveedor": "b", "precio": 4.0}]
    assert informes.informe_proveedor_13(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_sku_00_agrupa():
    filas = [{"sku": "a", "precio": 1.0}, {"sku": "a", "precio": 2.0}, {"sku": "b", "precio": 4.0}]
    assert importacion.normaliza_sku_00(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_familia_01_agrupa():
    filas = [{"familia": "a", "precio": 1.0}, {"familia": "a", "precio": 2.0}, {"familia": "b", "precio": 4.0}]
    assert importacion.normaliza_familia_01(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_marca_02_agrupa():
    filas = [{"marca": "a", "precio": 1.0}, {"marca": "a", "precio": 2.0}, {"marca": "b", "precio": 4.0}]
    assert importacion.normaliza_marca_02(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_proveedor_03_agrupa():
    filas = [{"proveedor": "a", "precio": 1.0}, {"proveedor": "a", "precio": 2.0}, {"proveedor": "b", "precio": 4.0}]
    assert importacion.normaliza_proveedor_03(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_almacen_04_agrupa():
    filas = [{"almacen": "a", "precio": 1.0}, {"almacen": "a", "precio": 2.0}, {"almacen": "b", "precio": 4.0}]
    assert importacion.normaliza_almacen_04(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_zona_05_agrupa():
    filas = [{"zona": "a", "precio": 1.0}, {"zona": "a", "precio": 2.0}, {"zona": "b", "precio": 4.0}]
    assert importacion.normaliza_zona_05(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_canal_06_agrupa():
    filas = [{"canal": "a", "precio": 1.0}, {"canal": "a", "precio": 2.0}, {"canal": "b", "precio": 4.0}]
    assert importacion.normaliza_canal_06(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_temporada_07_agrupa():
    filas = [{"temporada": "a", "precio": 1.0}, {"temporada": "a", "precio": 2.0}, {"temporada": "b", "precio": 4.0}]
    assert importacion.normaliza_temporada_07(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_talla_08_agrupa():
    filas = [{"talla": "a", "precio": 1.0}, {"talla": "a", "precio": 2.0}, {"talla": "b", "precio": 4.0}]
    assert importacion.normaliza_talla_08(filas) == {"a": 3.0, "b": 4.0}


def test_normaliza_color_09_agrupa():
    filas = [{"color": "a", "precio": 1.0}, {"color": "a", "precio": 2.0}, {"color": "b", "precio": 4.0}]
    assert importacion.normaliza_color_09(filas) == {"a": 3.0, "b": 4.0}
