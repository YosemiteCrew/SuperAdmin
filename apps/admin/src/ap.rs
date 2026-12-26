//! AP license listing and public discovery.
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    select: Columns,
    order_by: Issued,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Columns {
    id: bool,
    org_id: bool,
    instance_domain: bool,
    tier: bool,
    issued_at: bool,
    expires_at: bool,
    revoked_at: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Issued {
    issued_at: &'static str,
}

pub fn listing() -> Listing {
    Listing {
        select: Columns {
            id: true,
            org_id: true,
            instance_domain: true,
            tier: true,
            issued_at: true,
            expires_at: true,
            revoked_at: true,
        },
        order_by: Issued { issued_at: "desc" },
    }
}

#[derive(Default, Serialize)]
pub struct Counts {
    pub active: u32,
    pub revoked: u32,
}

impl Counts {
    pub fn record(&mut self, lifetime: Option<(f64, f64)>) {
        match lifetime {
            None => self.revoked += 1,
            Some((expiry, now)) => self.active += u32::from(expiry > now),
        }
    }
}

#[derive(Serialize)]
pub struct PublicHeaders {
    #[serde(rename = "Cache-Control")]
    cache_control: &'static str,
}

// Remote instances refresh both resources daily, including after key rotation.
const PUBLIC_HEADERS: PublicHeaders = PublicHeaders {
    cache_control: "public, max-age=86400, stale-while-revalidate=3600",
};

#[derive(Serialize)]
pub struct Revocations {
    query: Query,
    headers: PublicHeaders,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Query {
    r#where: Filter,
    select: Projection,
    order_by: Order,
}

#[derive(Serialize)]
struct Filter {
    #[serde(rename = "revokedAt")]
    revoked_at: NotNull,
}

#[derive(Serialize)]
struct NotNull {
    not: (),
}

#[derive(Serialize)]
struct Projection {
    id: bool,
}

#[derive(Serialize)]
struct Order {
    #[serde(rename = "revokedAt")]
    revoked_at: &'static str,
}

pub fn revocations() -> Revocations {
    Revocations {
        query: Query {
            r#where: Filter {
                revoked_at: NotNull { not: () },
            },
            select: Projection { id: true },
            order_by: Order { revoked_at: "desc" },
        },
        headers: PUBLIC_HEADERS,
    }
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum SigningKey {
    ExportPublicKey { headers: PublicHeaders },
    Unavailable { status: u16, error: &'static str },
}

pub fn signing_key(configured: bool) -> SigningKey {
    if configured {
        SigningKey::ExportPublicKey {
            headers: PUBLIC_HEADERS,
        }
    } else {
        SigningKey::Unavailable {
            status: 503,
            error: "AP signing not configured",
        }
    }
}
