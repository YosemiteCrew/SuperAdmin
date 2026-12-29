use crate::{Database, Settings, licenses};
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openssl::{
    error::ErrorStack,
    hash::MessageDigest,
    pkey::{Id, PKey, Public},
    rsa::{Padding, Rsa},
    sign::Verifier,
};
use serde::{Deserialize, Serialize};
use superadmin::licenseaccess::{Check, Decision, lookup};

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
    Ready(PublicKey, PKey<Public>),
}

fn derive(pem: &[u8], kid: Option<&str>) -> Result<(PublicKey, PKey<Public>), ErrorStack> {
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
    let document = PublicKey {
        kty: "RSA",
        n: URL_SAFE_NO_PAD.encode(rsa.n().to_vec()),
        e: URL_SAFE_NO_PAD.encode(rsa.e().to_vec()),
        kid: kid.unwrap_or("yc-ap-2026-01").to_owned(),
        usage: "sig",
        alg: "RS256",
    };
    Ok((document, key))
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
            Ok((document, key)) => Self::Ready(document, key),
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
            Self::Ready(key, _) => (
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

#[derive(Debug, PartialEq, Eq)]
pub enum LicenseAccess {
    Denied {
        status: u16,
        error: &'static str,
    },
    Active {
        org_id: String,
        instance_domain: String,
    },
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Claims {
    iss: String,
    aud: String,
    exp: f64,
    jti: String,
    org_id: String,
    instance_domain: String,
}

fn bearer(value: &str) -> Option<&str> {
    let token = superadmin::trim(value).strip_prefix("Bearer ")?;
    (!token.is_empty() && !token.contains(char::is_whitespace)).then_some(token)
}

fn decode<T: serde::de::DeserializeOwned>(segment: &str) -> Option<T> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(segment).ok()?).ok()
}

fn authentic(key: &PKey<Public>, input: &str, signature: &[u8]) -> Result<bool, ErrorStack> {
    let mut verifier = Verifier::new(MessageDigest::sha256(), key)?;
    verifier.set_rsa_padding(Padding::PKCS1)?;
    verifier.update(input.as_bytes())?;
    verifier.verify(signature)
}

fn accepted_header(header: &Header, kid: &str, bits: u32) -> bool {
    header.alg == "RS256" && header.kid == kid && bits >= 2048
}

impl Discovery {
    fn verified(&self, token: &str, now_ms: i64) -> Option<Claims> {
        let Self::Ready(document, key) = self else {
            return None;
        };
        let (input, signature) = token.rsplit_once('.')?;
        let (header, payload) = input.split_once('.')?;
        let header: Header = decode(header)?;
        if !accepted_header(&header, &document.kid, key.bits()) {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(signature).ok()?;
        if !authentic(key, input, &bytes).ok()? {
            return None;
        }
        let claims: Claims = decode(payload)?;
        if claims.iss != "yosemitecrew.com"
            || claims.aud != "activitypub"
            || claims.exp <= now_ms.div_euclid(1_000) as f64
            || claims.jti.is_empty()
            || claims.org_id.is_empty()
            || claims.instance_domain.is_empty()
        {
            return None;
        }
        Some(claims)
    }
}

impl Settings {
    pub async fn authenticate_license(
        &self,
        db: &Database,
        authorization: Option<&str>,
        now_ms: i64,
    ) -> Result<LicenseAccess, licenses::Error> {
        let token = authorization.and_then(bearer);
        let mut verified = None;
        let configured = !matches!(self.discovery, Discovery::Missing);
        let decision = lookup(configured, |check| match check {
            Check::Bearer => Ok(token.is_some()),
            Check::Verify => {
                verified = token.and_then(|value| self.discovery.verified(value, now_ms));
                Ok(verified.is_some())
            }
            _ => Err(licenses::Error::Invalid),
        })?;
        let result = match decision {
            Decision::Lookup => {
                let claims = verified.as_ref().ok_or(licenses::Error::Invalid)?;
                db.compare_license_record(&claims.jti, &claims.org_id, &claims.instance_domain)
                    .await?
            }
            other => other,
        };
        match (result, verified) {
            (Decision::Accept, Some(claims)) => Ok(LicenseAccess::Active {
                org_id: claims.org_id,
                instance_domain: claims.instance_domain,
            }),
            (Decision::Deny { status, error }, _) => Ok(LicenseAccess::Denied { status, error }),
            _ => Err(licenses::Error::Invalid),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use openssl::{pkey::Private, sign::Signer};
    use serde_json::{Value, json};

    fn settings() -> Settings {
        Settings::new("test".into(), None, false, false, None)
    }

    fn signed(key: &PKey<Private>, header: &Value, claims: &Value) -> String {
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let input = format!("{}.{}", part(header), part(claims));
        let mut signer = Signer::new(MessageDigest::sha256(), key).unwrap();
        signer.update(input.as_bytes()).unwrap();
        let signature = signer.sign_to_vec().unwrap();
        format!("Bearer {input}.{}", URL_SAFE_NO_PAD.encode(signature))
    }

    fn key_pair() -> (Settings, PKey<Private>) {
        let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let pem = String::from_utf8(key.public_key_to_pem().unwrap()).unwrap();
        (settings().with_signing_key(&pem, Some("edition")), key)
    }

    #[test]
    fn only_a_single_bearer_value_is_read() {
        assert_eq!(bearer("\u{feff} Bearer abc.xyz.123\n"), Some("abc.xyz.123"));
        for value in [
            "",
            "Bearer",
            "bearer x",
            "Bearer  x",
            "Bearer a b",
            "Bearer a\tb",
        ] {
            assert!(bearer(value).is_none());
        }
    }

    #[test]
    fn algorithm_key_name_and_size_must_match() {
        let mut header = Header {
            alg: "RS256".into(),
            kid: "current".into(),
        };
        assert!(accepted_header(&header, "current", 2048));
        assert!(accepted_header(&header, "current", 3072));
        assert!(!accepted_header(&header, "current", 2047));
        assert!(!accepted_header(&header, "other", 2048));
        header.alg = String::from("unknown");
        assert!(!accepted_header(&header, "current", 2048));
    }

    fn sample() -> Value {
        json!({"iss":"yosemitecrew.com","aud":"activitypub","exp":4,
            "orgId":"North 北","instanceDomain":"one.invalid","jti":"recent"})
    }

    fn rejected() -> Result<LicenseAccess, licenses::Error> {
        Ok(LicenseAccess::Denied {
            status: 401,
            error: "Unauthorized",
        })
    }

    #[tokio::test]
    async fn missing_settings_are_distinct_from_an_invalid_request() {
        let db = Database::closed_pool();
        assert_eq!(
            settings().authenticate_license(&db, None, 0).await,
            Ok(LicenseAccess::Denied {
                status: 503,
                error: "AP signing not configured"
            })
        );
        let unavailable = settings().with_signing_key("invalid", None);
        assert_eq!(
            unavailable
                .authenticate_license(&db, Some("Bearer a.b.c"), 0)
                .await,
            rejected()
        );
        let (ready, _) = key_pair();
        for header in [
            None,
            Some("not a bearer"),
            Some("Bearer x"),
            Some("Bearer x.y"),
            Some("Bearer x.y.z"),
            Some("Bearer a.b.c.d"),
        ] {
            assert_eq!(ready.authenticate_license(&db, header, 0).await, rejected());
        }
    }

    pub(crate) fn directory_sample() -> (Settings, String) {
        let (ready, key) = key_pair();
        let header = json!({"alg":"RS256","typ":"JWT","kid":"edition"});
        (ready, signed(&key, &header, &sample()))
    }

    #[tokio::test]
    async fn only_current_verified_claims_reach_the_record_read() {
        let (ready, key) = key_pair();
        let db = Database::closed_pool();
        let header = json!({"alg":"RS256","typ":"JWT","kid":"edition"});
        let value = signed(&key, &header, &sample());
        assert_eq!(
            ready.authenticate_license(&db, Some(&value), 3999).await,
            Err(licenses::Error::Unavailable)
        );
        assert_eq!(
            ready.authenticate_license(&db, Some(&value), 4000).await,
            rejected()
        );
        assert_eq!(
            ready.authenticate_license(&db, Some(&value), 5000).await,
            rejected()
        );
        let other = key_pair().0;
        assert_eq!(
            other.authenticate_license(&db, Some(&value), 3999).await,
            rejected()
        );
        for different in [
            json!({"alg":"other","kid":"edition"}),
            json!({"alg":"RS256","kid":"another"}),
        ] {
            let mismatch = signed(&key, &different, &sample());
            assert_eq!(
                ready.authenticate_license(&db, Some(&mismatch), 3999).await,
                rejected()
            );
        }
        for (field, invalid) in [
            ("iss", json!("unknown")),
            ("aud", json!("unknown")),
            ("exp", json!("4")),
            ("jti", json!("")),
            ("orgId", json!("")),
            ("instanceDomain", json!("")),
        ] {
            let mut input = sample();
            input[field] = invalid;
            let changed = signed(&key, &header, &input);
            assert_eq!(
                ready.authenticate_license(&db, Some(&changed), 3999).await,
                rejected(),
                "{field}"
            );
        }
    }
}
