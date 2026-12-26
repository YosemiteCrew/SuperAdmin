use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openssl::{
    error::ErrorStack,
    pkey::{Id, PKey},
    rsa::Rsa,
};
use serde::Serialize;

pub(crate) const PATH: &str = "/api/ap/signing-key.json";

#[derive(Serialize)]
pub(crate) struct PublicKey {
    kty: &'static str,
    n: String,
    e: String,
    kid: String,
    #[serde(rename = "use")]
    usage: &'static str,
    alg: &'static str,
}

#[derive(Serialize)]
struct KeySet<'a> {
    keys: [&'a PublicKey; 1],
}

#[derive(Serialize)]
struct Unavailable {
    error: &'static str,
}

pub(crate) enum Discovery {
    Missing,
    Invalid,
    Ready(PublicKey),
}

fn derive(pem: &[u8], kid: Option<&str>) -> Result<PublicKey, ErrorStack> {
    let key = PKey::public_key_from_pem(pem)
        .or_else(|_| Rsa::public_key_from_pem_pkcs1(pem).and_then(PKey::from_rsa))
        .or_else(|_| {
            let private = PKey::private_key_from_pem_callback(pem, |_| Err(ErrorStack::get()))?;
            PKey::public_key_from_der(&private.public_key_to_der()?)
        })?;
    if key.id() != Id::RSA {
        return Err(ErrorStack::get());
    }
    let rsa = key.rsa()?;
    Ok(PublicKey {
        kty: "RSA",
        n: URL_SAFE_NO_PAD.encode(rsa.n().to_vec()),
        e: URL_SAFE_NO_PAD.encode(rsa.e().to_vec()),
        kid: kid.unwrap_or("yc-ap-2026-01").to_owned(),
        usage: "sig",
        alg: "RS256",
    })
}

impl Discovery {
    pub(crate) fn new(value: &str, kid: Option<&str>) -> Self {
        let expanded = value.replace("\\n", "\n");
        let trimmed = expanded
            .trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()));
        if trimmed.is_empty() {
            return Self::Missing;
        }
        match derive(format!("{trimmed}\n").as_bytes(), kid) {
            Ok(key) => Self::Ready(key),
            Err(_) => Self::Invalid,
        }
    }

    pub(crate) fn response(&self) -> Response {
        match self {
            Self::Missing => (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Unavailable {
                    error: "AP signing not configured",
                }),
            )
                .into_response(),
            Self::Invalid => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            Self::Ready(key) => (
                [(
                    header::CACHE_CONTROL,
                    "public, max-age=86400, stale-while-revalidate=3600",
                )],
                Json(KeySet { keys: [key] }),
            )
                .into_response(),
        }
    }
}
