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

pub const SUMMARY_LABELS: [&str; 3] = ["Total issued", "Active", "Revoked"];

pub fn overview<T, E>(
    total: u32,
    counts: Counts,
    labels: [T; 3],
    table: T,
    mut element: impl FnMut(&'static str, serde_json::Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;

    let title = element(
        "h1",
        json!({
            "className": "font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children": "AP Federation",
        }),
        vec![],
    )?;
    let description = element(
        "p",
        json!({
            "className": "text-[13.5px] text-[color:var(--ink-muted)]",
            "children": "Manage ActivityPub license tokens for verified self-hosted PIMS instances",
        }),
        vec![],
    )?;
    let heading = element(
        "div",
        json!({"className":"flex flex-col gap-1"}),
        vec![title, description],
    )?;
    let metrics = [
        (
            total,
            "border-[var(--hairline)] bg-[var(--pill-raised)] text-[color:var(--ink-faint)]",
            "text-[color:var(--ink)]",
        ),
        (
            counts.active,
            "border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]",
            "",
        ),
        (
            counts.revoked,
            "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]",
            "",
        ),
    ];
    let mut pills = Vec::with_capacity(metrics.len());
    for (label, (count, tone, ink)) in labels.into_iter().zip(metrics) {
        let value = element(
            "span",
            json!({"className": format!("font-bold tabular-nums {ink}"), "children": count}),
            vec![],
        )?;
        pills.push(element(
            "span",
            json!({"className": format!("inline-flex h-[34px] flex-none items-center gap-[7px] rounded-full border px-[14px] text-[12px] font-semibold {tone}")}),
            vec![label, value],
        )?);
    }
    let summary = element(
        "div",
        json!({"className":"flex flex-wrap items-center gap-2"}),
        pills,
    )?;
    let header = element(
        "header",
        json!({"className":"flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between"}),
        vec![heading, summary],
    )?;
    element(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        vec![header, table],
    )
}
