//! Contrato de `exo::config`: precedencia, errores accionables y expansión
//! de `~`.
//!
//! Los tests de contenido (parseo, mensajes de error) llaman a `carga_desde`
//! directamente con una ruta de fichero temporal: no tocan el entorno del
//! proceso en absoluto, así que no compiten entre sí aunque cargo los corra
//! en paralelo. Solo `ruta_config_respeta_la_variable_de_entorno` toca
//! `EXO_CONFIG`, y es el único test del fichero que lo hace.

use std::io::Write;

/// Escribe un config temporal y devuelve su ruta. El `TempDir` se devuelve
/// también: si se dropea, el directorio desaparece bajo los pies del test.
fn config_temporal(contenido: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let ruta = dir.path().join("config.toml");
    let mut f = std::fs::File::create(&ruta).expect("crear config");
    f.write_all(contenido.as_bytes()).expect("escribir config");
    (dir, ruta)
}

const COMPLETO: &str = r#"
schema_version = 1

[kb]
path = "C:/kb/demo"
name = "demo"

[index]
db = "~/.exo/index.db"

[embeddings]
model = "jinaai/jina-embeddings-v2-base-es"
dims = 768
min_similarity = 0.35
"#;

#[test]
fn carga_un_config_completo() {
    let (_dir, ruta) = config_temporal(COMPLETO);
    let cfg = exo::config::carga_desde(&ruta).expect("carga");
    assert_eq!(cfg.schema_version, 1);
    assert_eq!(cfg.kb.name, "demo");
    assert_eq!(cfg.kb.path, std::path::PathBuf::from("C:/kb/demo"));
    assert_eq!(cfg.embeddings.dims, 768);
    assert_eq!(cfg.embeddings.min_similarity, 0.35);
}

#[test]
fn fichero_ausente_nombra_el_comando_de_arranque() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ruta = dir.path().join("no-existe.toml");
    let err = exo::config::carga_desde(&ruta).expect_err("debe fallar");
    let msg = format!("{err:#}");
    // El mensaje tiene que decirle al usuario qué ejecutar, no solo que falta
    // un fichero: es la diferencia entre un error y un callejón sin salida.
    assert!(
        msg.contains("exo init"),
        "mensaje sin salida accionable: {msg}"
    );
    assert!(msg.contains("no-existe.toml"), "mensaje sin la ruta: {msg}");
}

#[test]
fn clave_ausente_nombra_la_clave_y_la_ruta() {
    let sin_name = r#"
schema_version = 1

[kb]
path = "C:/kb/demo"

[index]
db = "~/.exo/index.db"

[embeddings]
model = "m"
dims = 768
min_similarity = 0.35
"#;
    let (_dir, ruta) = config_temporal(sin_name);
    let err = exo::config::carga_desde(&ruta).expect_err("debe fallar");
    let msg = format!("{err:#}");
    assert!(msg.contains("name"), "no nombra la clave: {msg}");
    assert!(msg.contains("config.toml"), "no nombra la ruta: {msg}");
}

#[test]
fn expande_tilde_en_rutas() {
    let home = exo::home_dir().expect("home");
    let expandida = exo::config::expande_tilde(std::path::Path::new("~/.exo/index.db"));
    assert_eq!(expandida, home.join(".exo/index.db"));
    // Una ruta que NO empieza por `~` se devuelve intacta, incluida una
    // absoluta de Windows con dos puntos.
    let absoluta = std::path::Path::new("C:/proyectos/kb");
    assert_eq!(exo::config::expande_tilde(absoluta), absoluta.to_path_buf());
}

#[test]
fn acepta_barras_de_windows_en_el_path_de_la_kb() {
    let con_backslash = r#"
schema_version = 1

[kb]
path = 'C:\proyectos\homework\kb-test'
name = "kb-test"

[index]
db = "~/.exo/index.db"

[embeddings]
model = "m"
dims = 768
min_similarity = 0.35
"#;
    let (_dir, ruta) = config_temporal(con_backslash);
    let cfg = exo::config::carga_desde(&ruta).expect("carga con backslashes");
    assert_eq!(
        cfg.kb.path,
        std::path::PathBuf::from(r"C:\proyectos\homework\kb-test")
    );
}

#[test]
fn toml_invalido_no_se_disfraza_de_clave_ausente() {
    let (_dir, ruta) = config_temporal("esto no es toml [[[");
    let err = exo::config::carga_desde(&ruta).expect_err("debe fallar");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("no es TOML válido"),
        "un parse error debe decir que es un parse error: {msg}"
    );
}

/// `ruta_config()` respeta `$EXO_CONFIG`, y una variable vacía se trata como
/// no definida (cae al default). Es el ÚNICO test del fichero que toca el
/// entorno del proceso; si algún día hay otro, ambos tienen que serializarse
/// con un mutex — el entorno es global y cargo corre estos tests en hilos del
/// mismo proceso.
#[test]
fn ruta_config_respeta_la_variable_de_entorno() {
    unsafe { std::env::set_var("EXO_CONFIG", "C:/ruta/explicita/config.toml") };
    let r = exo::config::ruta_config().expect("ruta");
    assert_eq!(r, std::path::PathBuf::from("C:/ruta/explicita/config.toml"));

    unsafe { std::env::set_var("EXO_CONFIG", "") };
    let r_vacia = exo::config::ruta_config().expect("ruta con env vacía");
    unsafe { std::env::remove_var("EXO_CONFIG") };
    assert_eq!(r_vacia, exo::home_dir().unwrap().join(".exo/config.toml"));
}

#[test]
fn uso_ausente_da_los_defaults_de_la_spec() {
    let (_dir, ruta) = config_temporal(COMPLETO);
    let cfg = exo::config::carga_desde(&ruta).expect("carga");
    assert_eq!(
        cfg.uso,
        exo::config::Uso {
            mapa: true,
            compromiso: false,
            bloqueo: false,
            mapa_cap: None
        }
    );
    assert_eq!(exo::config::uso_desde(&ruta), cfg.uso);
}

#[test]
fn uso_parcial_solo_pisa_lo_declarado() {
    let (_dir, ruta) = config_temporal(&format!(
        "{COMPLETO}
[uso]
bloqueo = true
"
    ));
    let u = exo::config::carga_desde(&ruta).expect("carga").uso;
    assert!(u.mapa && !u.compromiso && u.bloqueo, "{u:?}");
    assert_eq!(exo::config::uso_desde(&ruta), u);
}

#[test]
fn uso_completo() {
    let (_dir, ruta) = config_temporal(&format!(
        "{COMPLETO}
[uso]
mapa = false
compromiso = true
bloqueo = true
"
    ));
    let u = exo::config::carga_desde(&ruta).expect("carga").uso;
    assert!(!u.mapa && u.compromiso && u.bloqueo, "{u:?}");
}

#[test]
fn uso_desde_no_exige_el_resto_de_secciones() {
    let (_dir, ruta) = config_temporal(
        "[uso]
mapa = false
",
    );
    assert!(!exo::config::uso_desde(&ruta).mapa);
}

#[test]
fn uso_mapa_cap_se_lee_y_por_defecto_es_none() {
    let (_dir, ruta) = config_temporal("[uso]\nmapa_cap = 7000\n");
    assert_eq!(exo::config::uso_desde(&ruta).mapa_cap, Some(7000));
    let (_dir, ruta) = config_temporal(COMPLETO);
    assert_eq!(exo::config::uso_desde(&ruta).mapa_cap, None);
}

#[test]
fn uso_mal_tipado_da_defaults_y_error() {
    let (_dir, ruta) = config_temporal("[uso]\nmapa = \"si\"\n");
    let (u, e) = exo::config::uso_con_error(&ruta);
    assert_eq!(u, exo::config::Uso::default());
    assert!(e.unwrap().starts_with("[uso]:"));
    let (_dir, ruta) = config_temporal("[uso\n");
    assert!(
        exo::config::uso_con_error(&ruta)
            .1
            .unwrap()
            .starts_with("toml:")
    );
    // Ausente o sin [uso] no es error.
    assert_eq!(
        exo::config::uso_con_error(&ruta.with_file_name("no.toml")).1,
        None
    );
    let (_dir, ruta) = config_temporal(COMPLETO);
    assert_eq!(exo::config::uso_con_error(&ruta).1, None);
}
