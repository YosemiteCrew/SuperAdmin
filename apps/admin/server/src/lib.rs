mod database;
mod directory;
mod revocations;
mod signing_key;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::any,
};
use base64::{Engine, engine::general_purpose::STANDARD};
pub use database::{
    Database, ProbeFailure, campaigns, consent, contacts, disclosure, invitations, licenses,
    listing::ListingResult, notes, register::Register, rights,
};
pub use directory::{ClinicDirectory, DirectoryUnavailable};
pub use revocations::Revocations;
use serde::Serialize;
use sha2::{Digest, Sha256};
pub use signing_key::LicenseAccess;
use std::{sync::Arc, time::SystemTime};
use subtle::ConstantTimeEq;
use superadmin::deadlines::{epoch_millis, iso_timestamp};
use superadmin::health::public_health;
use uuid::Uuid;

pub trait Probe: Send + Sync + 'static {
    fn ready(&self) -> impl Future<Output = bool> + Send;

    fn check(&self) -> impl Future<Output = Result<(), ProbeFailure>> + Send {
        async {
            self.ready()
                .await
                .then_some(())
                .ok_or(ProbeFailure::Connection)
        }
    }
}

pub struct Settings {
    environment: String,
    expected: Option<[u8; 32]>,
    contact: bool,
    consent: bool,
    discovery: signing_key::Discovery,
    build: Option<String>,
}

impl Settings {
    pub fn new(
        environment: String,
        credentials: Option<&str>,
        contact: bool,
        consent: bool,
        build: Option<&str>,
    ) -> Self {
        let expected = credentials
            .filter(|s| {
                !s.contains(['\r', '\n'])
                    && s.split_once(':')
                        .is_some_and(|(user, password)| !user.is_empty() && !password.is_empty())
            })
            .map(|s| Sha256::digest(format!("Basic {}", STANDARD.encode(s))).into());
        let build = build
            .map(|s| {
                s.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
            })
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        Self {
            environment,
            discovery: signing_key::Discovery::Missing,
            expected,
            contact,
            consent,
            build,
        }
    }

    pub fn with_signing_key(mut self, value: &str, kid: Option<&str>) -> Self {
        self.discovery = signing_key::Discovery::new(value, kid);
        self
    }

    fn production(&self) -> bool {
        self.environment == "production"
    }

    fn refusal(&self, headers: &HeaderMap) -> Option<Response> {
        let Some(expected) = self.expected else {
            return self
                .production()
                .then(|| StatusCode::SERVICE_UNAVAILABLE.into_response());
        };
        let mut values = headers.get_all(header::AUTHORIZATION).iter();
        if let Some(value) = values.next()
            && values.next().is_none()
            && bool::from(expected.ct_eq(&Sha256::digest(value.as_bytes())))
        {
            return None;
        }
        Some(
            (
                StatusCode::UNAUTHORIZED,
                [(header::WWW_AUTHENTICATE, "Basic realm=\"Login\"")],
            )
                .into_response(),
        )
    }
}

#[derive(Serialize)]
struct Reason {
    name: &'static str,
    code: Option<&'static str>,
}

impl From<ProbeFailure> for Reason {
    fn from(error: ProbeFailure) -> Self {
        match error {
            ProbeFailure::Interrupted => Self {
                name: "Error",
                code: None,
            },
            ProbeFailure::Connection | ProbeFailure::Timeout | ProbeFailure::Query => Self {
                name: "PrismaClientKnownRequestError",
                code: Some("P2010"),
            },
        }
    }
}

#[derive(Serialize)]
struct Intake {
    contact: &'static str,
    consent: &'static str,
}
#[derive(Serialize)]
struct Payload<'a> {
    status: &'static str,
    database: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<Reason>,
    intake: Intake,
    uptime: i64,
    timestamp: String,
    env: &'a str,
    #[serde(rename = "buildSha")]
    build_sha: Option<&'a str>,
}

struct Service<P, C> {
    settings: Settings,
    probe: P,
    clock: C,
    start: Option<i64>,
}

impl<P: Probe + Revocations, C: Fn() -> SystemTime> Service<P, C> {
    async fn handle(&self, uri: axum::http::Uri, method: Method, headers: &HeaderMap) -> Response {
        if method != Method::GET {
            if let Some(response) = self.settings.refusal(headers) {
                return response;
            }
            if method == Method::OPTIONS {
                return (
                    StatusCode::NO_CONTENT,
                    [(header::ALLOW, "GET, HEAD, OPTIONS")],
                )
                    .into_response();
            }
            if method != Method::HEAD {
                return StatusCode::METHOD_NOT_ALLOWED.into_response();
            }
        }
        if uri.path() == signing_key::PATH {
            return self.settings.discovery.response();
        }
        if uri.path() == revocations::PATH {
            return revocations::list(&self.probe).await;
        }
        let probe = self.probe.check().await;
        let s = &self.settings;
        let (Some(start), Some(now), Some(timestamp)) = (
            self.start,
            epoch_millis((self.clock)()),
            epoch_millis((self.clock)()).and_then(iso_timestamp),
        ) else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        let health = public_health(
            probe.is_ok(),
            s.contact,
            s.consent,
            start as f64,
            now as f64,
        );
        let body = Payload {
            status: health.status,
            database: health.database,
            reason: probe.err().map(Reason::from),
            intake: Intake {
                contact: health.contact,
                consent: health.consent,
            },
            uptime: health.uptime as i64,
            timestamp,
            env: &s.environment,
            build_sha: s.build.as_deref(),
        };
        (
            StatusCode::from_u16(health.http_status).expect("valid health status"),
            [(header::CACHE_CONTROL, "no-store, max-age=0")],
            Json(body),
        )
            .into_response()
    }
}

pub fn router<P: Probe + Revocations, C: Fn() -> SystemTime + Send + Sync + 'static>(
    settings: Settings,
    probe: P,
    clock: C,
) -> Router {
    let start = epoch_millis(clock());
    let service = Arc::new(Service {
        settings,
        probe,
        clock,
        start,
    });
    let handler = |State(s): State<Arc<Service<P, C>>>,
                   uri: axum::http::Uri,
                   method: Method,
                   headers: HeaderMap| async move {
        let mut response = s.handle(uri, method, &headers).await;
        secure(response.headers_mut(), s.settings.production());
        response
    };
    Router::new()
        .route("/api/health", any(handler))
        .route(revocations::PATH, any(handler))
        .route(signing_key::PATH, any(handler))
        .with_state(service)
}

fn secure(headers: &mut HeaderMap, production: bool) {
    for (name, value) in [
        ("x-robots-tag", "noindex, nofollow"),
        ("x-dns-prefetch-control", "on"),
        ("x-frame-options", "SAMEORIGIN"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), autoplay=(), payment=(), usb=(), magnetometer=(), gyroscope=(), accelerometer=(), interest-cohort=()",
        ),
        ("cross-origin-opener-policy", "same-origin-allow-popups"),
        ("cross-origin-resource-policy", "same-origin"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    let nonce = STANDARD.encode(Uuid::new_v4().to_string());
    let (eval, ws, upgrade) = if production {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            header::HeaderValue::from_static("max-age=63072000; includeSubDomains; preload"),
        );
        ("", "", "; upgrade-insecure-requests")
    } else {
        (" 'unsafe-eval'", " ws://localhost:* wss://localhost:*", "")
    };
    let policy = format!(
        "default-src 'self'; script-src 'self' 'nonce-{nonce}' 'strict-dynamic'{eval}; \
        style-src 'self' 'unsafe-inline' https://fonts.googleapis.com https://api.fontshare.com; \
        img-src 'self' data: blob:; font-src 'self' https://fonts.gstatic.com https://cdn.fontshare.com; \
        connect-src 'self'{ws}; frame-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self'; object-src 'none'{upgrade}"
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        policy.parse().expect("valid policy"),
    );
}
