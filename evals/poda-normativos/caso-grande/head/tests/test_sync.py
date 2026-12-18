from precios.sync import sincroniza


def test_sincroniza_cuenta_las_filas():
    assert sincroniza([{"sku": "a"}, {"sku": "b"}], "dev") == 2
