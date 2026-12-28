use admin_server::{Probe, Revocations, Settings, router};
use openssl::{pkey::PKey, rsa::Rsa, symm::Cipher};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::{Duration, SystemTime},
};
use tokio::net::TcpListener;

struct NoDatabase;
impl Probe for NoDatabase {
    async fn ready(&self) -> bool {
        panic!("unexpected health probe")
    }
}
impl Revocations for NoDatabase {
    async fn revoked_ids(&self) -> Option<Vec<String>> {
        panic!("unexpected revocation lookup")
    }
}

async fn serve(value: &str, kid: Option<&str>, gate: Option<&str>) -> SocketAddr {
    let settings =
        Settings::new("production".into(), gate, false, false, None).with_signing_key(value, kid);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router(settings, NoDatabase, SystemTime::now))
            .await
            .unwrap()
    });
    address
}

fn request(address: SocketAddr, method: &str, auth: &str, status: u16) -> (String, String) {
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(3)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(socket,"{method} /api/ap/signing-key.json?x=1 HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n").unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();
    let (headers, body) = reply.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with(&format!("HTTP/1.1 {status} ")));
    assert!(
        headers.contains("content-security-policy: ")
            && headers.contains("strict-transport-security: ")
    );
    (headers.to_owned(), body.to_owned())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn missing_and_invalid_have_distinct_uncached_responses() {
    for value in ["", " \u{feff}\\n\t\n"] {
        let (h, b) = request(serve(value, None, None).await, "GET", "", 503);
        assert!(!h.contains("max-age=86400"));
        assert!(b == r#"{"error":"AP signing not configured"}"#);
    }
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let encrypted = key
        .private_key_to_pem_pkcs8_passphrase(Cipher::aes_256_cbc(), uuid::Uuid::new_v4().as_bytes())
        .unwrap();
    let other = PKey::generate_ed25519()
        .unwrap()
        .public_key_to_pem()
        .unwrap();
    for value in [b"invalid".as_slice(), &encrypted, &other] {
        let (h, b) = request(
            serve(std::str::from_utf8(value).unwrap(), Some("omitted"), None).await,
            "GET",
            "",
            500,
        );
        assert!(!h.contains("max-age=86400") && !h.contains("omitted") && b.is_empty());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn public_projection_matches_across_formats_and_isolated_settings() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let rsa = Rsa::generate(2048).unwrap();
    let n = URL_SAFE_NO_PAD.encode(rsa.n().to_vec());
    let e = URL_SAFE_NO_PAD.encode(rsa.e().to_vec());
    let key = PKey::from_rsa(rsa.clone()).unwrap();
    for (bytes, kid) in [
        (key.private_key_to_pem_pkcs8().unwrap(), None),
        (rsa.private_key_to_pem().unwrap(), Some("")),
        (key.public_key_to_pem().unwrap(), Some("雪")),
        (rsa.public_key_to_pem_pkcs1().unwrap(), Some("two")),
    ] {
        let pem = std::str::from_utf8(&bytes).unwrap();
        for value in [
            pem.to_string(),
            format!("\u{feff} {} ", pem.replace('\n', "\\n")),
        ] {
            let address = serve(&value, kid, None).await;
            let (headers, body) = request(address, "GET", "", 200);
            assert!(
                headers
                    .contains("cache-control: public, max-age=86400, stale-while-revalidate=3600")
            );
            let id = kid.unwrap_or("yc-ap-2026-01");
            assert!(
                body == format!(
                    r#"{{"keys":[{{"kty":"RSA","n":"{n}","e":"{e}","kid":"{id}","use":"sig","alg":"RS256"}}]}}"#
                )
            );
            let (again, second) = request(address, "GET", "", 200);
            assert!(body == second && headers != again);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn only_get_is_public() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let public = Rsa::generate(2048).unwrap().public_key_to_pem().unwrap();
    let pem = std::str::from_utf8(&public).unwrap();
    let closed = serve(pem, None, None).await;
    let gate = format!("test:{}", uuid::Uuid::new_v4());
    let address = serve(pem, None, Some(&gate)).await;
    let auth = format!("Authorization: Basic {}\r\n", STANDARD.encode(gate));
    request(address, "GET", "", 200);
    for (method, status) in [("HEAD", 200), ("OPTIONS", 204), ("POST", 405), ("PUT", 405)] {
        request(closed, method, "", 503);
        let (challenge, _) = request(address, method, "", 401);
        assert!(challenge.contains("www-authenticate: Basic"));
        let (h, b) = request(address, method, &auth, status);
        assert!(b.is_empty());
        if method == "HEAD" {
            assert!(h.contains("max-age=86400"))
        }
        if method == "OPTIONS" {
            assert!(h.contains("allow: GET, HEAD, OPTIONS"))
        }
    }
}
