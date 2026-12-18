from precios.descuento import aplica, redondea


def test_descuento_del_150_por_ciento_no_baja_de_cero():
    assert aplica(10.0, 150) == 0.0


def test_redondea_a_centimos():
    assert redondea(9.999) == 10.0
