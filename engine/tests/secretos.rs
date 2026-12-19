//! Los fixtures con forma de secreto se construyen por concatenación: un
//! literal completo dispararía el push protection del remoto.

use exo::secretos::{Escaneo, MARCA_PERMITE, Nivel, escanea, prosa_con_credencial};

fn alnum(n: usize) -> String {
    "aB3dE5gH7jK9mN1pQ3sT5vW7yZ0cF2hJ4kL6"
        .chars()
        .cycle()
        .take(n)
        .collect()
}

fn gh(fam: &str, n: usize) -> String {
    format!("gh{}_{}", fam, alnum(n))
}

fn reglas(e: &Escaneo) -> Vec<&'static str> {
    e.hallazgos.iter().map(|h| h.regla).collect()
}

fn nivel_a(e: &Escaneo) -> usize {
    e.hallazgos
        .iter()
        .filter(|h| matches!(h.nivel, Nivel::A))
        .count()
}

#[test]
fn github_token_clasico() {
    let e = escanea(&format!("token {}", gh("p", 36)));
    assert_eq!(reglas(&e), ["github-token"]);
    assert!(matches!(e.hallazgos[0].nivel, Nivel::A));
}

#[test]
fn github_token_familias() {
    for fam in ["o", "u", "s", "r"] {
        let e = escanea(&gh(fam, 36));
        assert_eq!(reglas(&e), ["github-token"], "familia {fam}");
    }
    let pat = format!(
        "github{}pat_{}",
        "_",
        "aB3dE5gH7jK9mN1pQ3sT5vW7yZ0cF2hJ4kL6_".repeat(3)
    );
    let pat = &pat[..11 + 82];
    assert_eq!(reglas(&escanea(pat)), ["github-token"]);
}

#[test]
fn github_prefijo_corto_no_dispara() {
    assert!(escanea(&gh("p", 10)).hallazgos.is_empty());
    assert!(
        escanea(&format!("la palabra gh{}_xxx", "p"))
            .hallazgos
            .is_empty()
    );
}

#[test]
fn gitlab_token() {
    let e = escanea(&format!("glp{}-{}", "at", "aB3-dE5_gH7jK9mN1pQ3s"));
    assert_eq!(reglas(&e), ["gitlab-token"]);
}

#[test]
fn largos_minimos_de_gitlab_slack_y_sk() {
    assert!(
        escanea(&format!("glp{}-{}", "at", alnum(19)))
            .hallazgos
            .is_empty()
    );
    assert!(
        escanea(&format!("xox{}-{}", "b", alnum(9)))
            .hallazgos
            .is_empty()
    );
    assert!(
        escanea(&format!("s{}{}", "k-", alnum(19)))
            .hallazgos
            .is_empty()
    );
    assert_eq!(
        reglas(&escanea(&format!("s{}{}", "k-", alnum(20)))),
        ["sk-key"]
    );
}

#[test]
fn slack_token() {
    for p in ["b", "p"] {
        let e = escanea(&format!("xox{}-{}", p, "1234567890-abc"));
        assert_eq!(reglas(&e), ["slack-token"], "{p}");
    }
    assert!(
        escanea(&format!("xox{}-{}", "o", "1234567890-abc"))
            .hallazgos
            .is_empty()
    );
}

#[test]
fn aws_access_key() {
    let clave = format!("AK{}{}", "IA", "ABCDEFGH01234567");
    assert_eq!(reglas(&escanea(&clave)), ["aws-access-key"]);
    let minus = format!("AK{}{}", "IA", "abcdefgh01234567");
    assert!(escanea(&minus).hallazgos.is_empty());
    for dentro in [format!("xx{clave}"), format!("{clave}yy")] {
        assert!(escanea(&dentro).hallazgos.is_empty(), "{dentro}");
    }
}

#[test]
fn sk_key() {
    for p in ["", "ant-", "proj-"] {
        let e = escanea(&format!("s{}{}{}", "k-", p, alnum(24)));
        assert_eq!(reglas(&e), ["sk-key"], "{p}");
    }
    assert!(escanea("usa sk-learn para eso").hallazgos.is_empty());
    assert!(
        escanea(&format!("s{}{}", "k-", alnum(8)))
            .hallazgos
            .is_empty()
    );
}

#[test]
fn pem_con_cuerpo() {
    for alg in ["RSA ", "OPENSSH ", "EC ", ""] {
        let t = format!(
            "intro\n-----BEGIN {alg}PRIVATE KEY-----\n{}\n-----END {alg}PRIVATE KEY-----\n",
            alnum(40)
        );
        for t in [t.clone(), t.replace('\n', "\r\n")] {
            let e = escanea(&t);
            assert_eq!(reglas(&e), ["private-key"], "alg {alg:?}");
            assert_eq!(e.hallazgos[0].linea, 2);
        }
    }
}

#[test]
fn pem_con_cuerpo_indentado() {
    let t = format!("-----BEGIN PRIVATE KEY-----\n   {}  \n", alnum(40));
    assert_eq!(reglas(&escanea(&t)), ["private-key"]);
}

#[test]
fn pem_con_cuerpo_corto_no_dispara() {
    let t = "-----BEGIN PRIVATE KEY-----\nabcdefghij\n";
    assert!(escanea(t).hallazgos.is_empty());
}

#[test]
fn pem_sin_cuerpo_no_dispara() {
    let e = escanea("busca `-----BEGIN PRIVATE KEY-----` en el repo y avisa");
    assert!(e.hallazgos.is_empty());
}

#[test]
fn tarjeta_luhn_valida() {
    for t in [
        "4111 1111 1111 1111",
        "4111-1111-1111-1111",
        "4111111111111111",
    ] {
        let e = escanea(&format!("pago {t} ok"));
        assert_eq!(reglas(&e), ["card-number"], "{t}");
    }
}

#[test]
fn tarjeta_luhn_rota() {
    assert!(escanea("4111 1111 1111 1112").hallazgos.is_empty());
}

#[test]
fn tarjeta_iin_desconocido() {
    // Luhn-válido (comprobado a mano) pero empieza por 9.
    assert!(escanea("9111111111111110").hallazgos.is_empty());
    // Luhn-válido y empieza por 4, pero un Visa no tiene 17 dígitos.
    assert!(escanea("41111111111000001").hallazgos.is_empty());
    for ok in [
        "5555555555554444",
        "2223003122003222",
        "378282246310005",
        "6011111111111117",
        "6500000000000002",
    ] {
        assert_eq!(reglas(&escanea(ok)), ["card-number"], "{ok}");
    }
}

#[test]
fn digitos_dentro_de_hex_no_son_tarjeta() {
    let sha = format!(
        "{}{}{}",
        "e3b0c442", "4111111111111111", "98fc1c149afbf4c8996fb92427ae41e4"
    );
    assert_eq!(sha.len(), 56);
    assert!(escanea(&sha).hallazgos.is_empty());
    assert!(escanea(&format!("{sha}ab")).hallazgos.is_empty());
    assert!(escanea("abc4111111111111111 fin").hallazgos.is_empty());
    assert!(
        escanea(&format!("4111111111111111{}", "abcdef0123456789"))
            .hallazgos
            .is_empty()
    );
}

#[test]
fn decimal_largo_no_es_tarjeta() {
    assert!(escanea("0.4237585663795471").hallazgos.is_empty());
    assert!(escanea("1,5105105105105100").hallazgos.is_empty());
}

#[test]
fn prosa_tecnica_limpia() {
    let t = "commit 5e8a1b2c3d4f60718293a4b5c6d7e8f901234567\n\
        sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n\
        id 123e4567-e89b-12d3-a456-426614174000\n\
        ver arXiv 2307.00714 y ts 1700000000000\n\
        https://ejemplo.org/buscar?q=exocortex+memoria&page=2&sort=relevancia&lang=es&ref=abcdef0123456789\n";
    assert_eq!(nivel_a(&escanea(t)), 0);
}

#[test]
fn asignacion_generica_es_nivel_b() {
    for forma in ["password=", "token: ", "secret = ", "api_key="] {
        let e = escanea(&format!("{forma}{}", alnum(20)));
        assert_eq!(reglas(&e), ["generic-assignment"], "{forma}");
        assert!(matches!(e.hallazgos[0].nivel, Nivel::B), "{forma}");
    }
}

#[test]
fn asignacion_con_token_conocido_no_duplica() {
    let e = escanea(&format!("token={}", gh("p", 36)));
    assert_eq!(reglas(&e), ["github-token"]);
}

#[test]
fn asignacion_placeholder_no_dispara() {
    let hex40 = "5e8a1b2c3d4f60718293a4b5c6d7e8f901234567";
    let t = format!(
        "password=<tu-contraseña>\ntoken=$TOKEN\nsecret=${{X}}\npassword={}\ntoken={hex40}\ntoken=123e4567-e89b-12d3-a456-426614174000\n",
        "x".repeat(16)
    );
    assert!(escanea(&t).hallazgos.is_empty());
}

#[test]
fn marca_permite() {
    let e = escanea(&format!("{} {MARCA_PERMITE}", gh("p", 36)));
    assert!(e.hallazgos.is_empty());
    assert_eq!(e.permitidas, 1);
}

#[test]
fn marca_no_cubre_otras_lineas() {
    let e = escanea(&format!("{MARCA_PERMITE}\nnada\n{}", gh("p", 36)));
    assert_eq!(e.hallazgos.len(), 1);
    assert_eq!(e.hallazgos[0].linea, 3);
}

#[test]
fn muestra_enmascarada() {
    let tok = gh("p", 36);
    let e = escanea(&tok);
    assert_eq!(e.hallazgos[0].muestra, format!("gh{}_…(40)", "p"));
    assert!(!e.hallazgos[0].muestra.contains(&tok[5..]));
    let pem = format!("-----BEGIN PRIVATE KEY-----\n{}\n", alnum(40));
    assert_eq!(escanea(&pem).hallazgos[0].muestra, "private-key");
    assert_eq!(
        escanea("4111111111111111").hallazgos[0].muestra,
        "card-number"
    );
    // La asignación genérica tampoco filtra ni un carácter del valor.
    let g = escanea(&format!("password={}", alnum(20)));
    assert_eq!(g.hallazgos[0].muestra, "generic-assignment");
}

#[test]
fn varios_en_un_texto() {
    for sep in ["\n", "\r\n"] {
        let lineas = [
            "uno",
            &gh("p", 36),
            "tres",
            "cuatro",
            &format!("AK{}{}", "IA", "ABCDEFGH01234567"),
            "seis",
            "siete",
            "ocho",
            "pago 4111 1111 1111 1111",
        ];
        let e = escanea(&lineas.join(sep));
        let ls: Vec<usize> = e.hallazgos.iter().map(|h| h.linea).collect();
        assert_eq!(ls, [2, 5, 9], "sep {sep:?}");
    }
}

#[test]
fn digitos_unicode_no_hacen_panico() {
    for t in [
        "１２３４５",
        "pago １２３４５６７８９０１２３４５６ ok",
        "رقم ٤١١١١١١١١١١١١١١١ فقط",
        "x ١٢٣ 4111 ١١١١ ١١١١ ١١١١",
        "٤١١١ ١١١١ ١١١١ ١١١١",
    ] {
        assert_eq!(nivel_a(&escanea(t)), 0, "{t}");
    }
}

#[test]
fn sk_solo_minusculas_y_guiones_no_es_clave() {
    assert!(
        escanea("usa sk-learn-pipeline-with-grid-search")
            .hallazgos
            .is_empty()
    );
    assert_eq!(
        reglas(&escanea(&format!("s{}{}", "k-", alnum(24)))),
        ["sk-key"]
    );
}

#[test]
fn secreto_pegado_a_no_ascii_se_detecta() {
    let aws = format!("AK{}{}", "IA", "ABCDEFGH01234567");
    let sk = format!("s{}{}", "k-", alnum(24));
    for (t, regla) in [
        (format!("密钥{aws}"), "aws-access-key"),
        (format!("{aws}密钥"), "aws-access-key"),
        (format!("密钥{sk}"), "sk-key"),
        (format!("ñ{}", gh("p", 36)), "github-token"),
        (format!("“{}”", gh("p", 36)), "github-token"),
        (format!("—{}—", gh("p", 36)), "github-token"),
        (format!("é{}é", gh("p", 36)), "github-token"),
    ] {
        assert_eq!(reglas(&escanea(&t)), [regla], "{t}");
    }
    assert_eq!(reglas(&escanea("é4111111111111111é")), ["card-number"]);
}

#[test]
fn secreto_pegado_a_ascii_alfanumerico_sigue_sin_casar() {
    let aws = format!("AK{}{}", "IA", "ABCDEFGH01234567");
    assert!(escanea(&format!("x{aws}")).hallazgos.is_empty());
    assert!(escanea(&format!("{aws}x")).hallazgos.is_empty());
    assert!(escanea(&format!("x{}", gh("p", 36))).hallazgos.is_empty());
    assert!(escanea(&format!("{}x", gh("p", 36))).hallazgos.is_empty());
}

#[test]
fn credenciales_en_formatos_comunes() {
    for (texto, regla) in [
        (
            r#"{"password": "hunter2hunter2hunter2"}"#,
            "generic-assignment",
        ),
        (
            "mysql --password hunter2hunter2hunter2",
            "generic-assignment",
        ),
        (
            "postgres://admin:S3cr3tPassw0rd99@db.internal/prod",
            "url-credentials",
        ),
        (
            "Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123",
            "bearer-jwt",
        ),
        (
            "x eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmN",
            "bearer-jwt",
        ),
    ] {
        assert_eq!(reglas(&escanea(texto)), [regla], "{texto}");
    }
    assert!(
        escanea("http://user:@host/ y https://example.com/a:b@c")
            .hallazgos
            .is_empty()
    );
}

#[test]
fn prosa_que_nombra_una_credencial_y_trae_su_valor() {
    for l in [
        "la contraseña de staging es Hunter2Secreto99, úsala",
        "La contrasen\u{303}a de staging es Hunter2Secreto99",
        "usa Hunter2Secreto99 como CONTRASEÑA en staging",
        "the staging password (Hunter2Secreto99) still works",
        "el token de prod es abc123def456",
        "la clave de la API es XyZ-99-kkkk",
        "la api key nueva: `q9w8e7r6t5`",
        "API_KEY de staging -> q9w8e7r6t5",
        "credenciales de la base: admin / S3guro!2026",
        "passphrase del certificado: correcta#bateria",
        "el secreto compartido es tr0ub4dor&3",
        "el pwd de root es Passw0rd!",
        "rotated the access key, new one is AbCd1234EfGh",
        "la contraseña es hunter2",
        "la contraseña de staging es correct-horse-battery, úsala",
    ] {
        assert!(prosa_con_credencial(l), "{l}");
    }
}

#[test]
fn prosa_que_solo_habla_de_credenciales_o_solo_trae_identificadores() {
    for l in [
        // Nombra la credencial y no trae valor.
        "Arreglé la rotación del token de sesión y la validación de la contraseña.",
        "La clave es mover el filtro al único sitio por el que pasa todo.",
        "El filtro de secretos ya descarta la prosa; faltan los tests.",
        "Reduje el prompt de 1200 tokens a 800.",
        "el PIN de la contraseña son 4 cifras y el token caduca en 3600 s",
        "¡Contraseña cambiada! ¿Seguimos con el token?",
        // Trae identificadores con dígitos y no nombra ninguna credencial.
        "Moví `let ociosa` en captura.rs:267 y el parche de memauto-v2 vuelve a aplicar.",
        "commit 5e8a1b2c3d4f60718293a4b5c6d7e8f901234567 en la rama fabrica-v2",
        "",
    ] {
        assert!(!prosa_con_credencial(l), "{l}");
    }
}

/// Límite declarado: un valor opaco sin la palabra que lo nombra pasa. La regla que lo cazaba
/// (>= 8 alfanuméricos con mayúscula, minúscula y dígito) tiraba cualquier línea con un
/// identificador corriente y dejaba las entradas sin sus commits.
#[test]
fn un_identificador_camelcase_con_digito_no_es_una_credencial() {
    for l in [
        "feat: añade OAuth2Client al login",
        "fix: Sha256Hasher no rellenaba el último bloque",
        "refactor: Utf8Decoder e IPv4Address fuera de core",
        "usa Zx9Qw7Lm2k en staging, es la de siempre",
    ] {
        assert!(!prosa_con_credencial(l), "{l}");
    }
}

// issue 330: falsos positivos de nivel A que bloqueaban `exo write` y el
// pre-commit de la KB.
#[test]
fn referencias_placeholders_y_juguetes_no_son_nivel_a() {
    for t in [
        "git clone https://x-access-token:$GITHUB_TOKEN@github.com/o/r",
        "psql postgres://${DB_USER}:${DB_PASS}@db/x",
        "redis://default:${REDIS_PASSWORD}@host",
        "postgres://postgres:postgres@localhost",
        "Authorization: Bearer YOUR_ANTHROPIC_API_KEY_HERE",
        "ids: 4096 1024 2048 5121",
        "set URL=https://u:%DB_PASS%@host/x",
        "curl https://bot:<TOKEN>@api.example.com",
        "postgres://user:password@localhost/dev",
    ] {
        assert_eq!(nivel_a(&escanea(t)), 0, "{t}");
    }
}

#[test]
fn tarjeta_separada_sin_contexto_es_nivel_b_y_se_redacta() {
    let e = escanea("ids: 4096 1024 2048 5121");
    assert_eq!(reglas(&e), ["card-number"]);
    assert!(matches!(e.hallazgos[0].nivel, Nivel::B));
    assert!(!exo::secretos::redacta("ids: 4096 1024 2048 5121").contains("5121"));
    // Con palabra de pago, o contigua, sigue en A.
    for t in [
        "tarjeta 4096 1024 2048 5121",
        "visa: 4111-1111-1111-1111",
        "4111111111111111",
    ] {
        assert_eq!(nivel_a(&escanea(t)), 1, "{t}");
    }
}

#[test]
fn credencial_real_junto_a_referencia_sigue_en_a() {
    for t in [
        "postgres://${DB_USER}:S3cr3tPassw0rd99@db/x",
        "redis://default:Xk9$Rr2pQw@host",
        "Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123",
        "Authorization: Bearer YOUR_KEY_HERE_abcdefghijklmnop0123",
    ] {
        assert_eq!(nivel_a(&escanea(t)), 1, "{t}");
    }
}

// Review de #330: las exenciones no pueden tragarse una contraseña real con
// forma de variable o de placeholder, ni una tarjeta contigua con un número delante.
#[test]
fn exenciones_no_tragan_contrasenas_con_forma_de_variable() {
    for t in [
        "postgres://admin:$uperS3cretPw2024@db",
        "postgres://admin:PROD_DB_PASS_2024@db",
        "postgres://admin:%Pr0dPass%@db",
        "postgres://admin:<S3cr3tPw2024>@db",
        "Authorization: Bearer AB12CD34EF56GH78_IJ90KL12MN34",
    ] {
        assert_eq!(nivel_a(&escanea(t)), 1, "{t}");
    }
}

#[test]
fn tarjeta_contigua_tras_un_numero_sigue_en_a() {
    for p in 400..500 {
        let t = format!("pedido {p} 4111111111111111");
        assert_eq!(nivel_a(&escanea(&t)), 1, "{t}");
    }
}
