use serde::Serialize;

pub const MISSING_KEY: &str = "AP signing key not configured";

fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').all(|label| {
            let bytes = label.as_bytes();
            (1..=63).contains(&bytes.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && bytes
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
        })
}

pub fn validate(org_length: usize, host: &str, tier: &str) -> Result<(), &'static str> {
    if org_length == 0 {
        Err("orgId is required")
    } else if !valid_host(host) {
        Err("instanceDomain must be a valid hostname (no scheme, no path)")
    } else if !matches!(tier, "free" | "pro" | "enterprise") {
        Err("tier must be one of: free, pro, enterprise")
    } else {
        Ok(())
    }
}

pub struct Lifetime {
    pub issued: f64,
    pub expires: f64,
}

pub fn lifetime(now_ms: f64, ttl_seconds: f64) -> Lifetime {
    let issued = (now_ms / 1000.0).floor();
    Lifetime {
        issued,
        expires: issued + ttl_seconds,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveToken {
    pub id: String,
    pub revoked_at: Option<()>,
}

pub fn revocation(id: String) -> Option<ActiveToken> {
    ((1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .then_some(ActiveToken {
            id,
            revoked_at: None,
        })
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Completion {
    pub action: &'static str,
    pub target_type: &'static str,
    pub path: &'static str,
}

impl Completion {
    pub fn issued() -> Self {
        Self {
            action: "ap_token.issue",
            target_type: "ap_token",
            path: "/ap",
        }
    }

    pub fn revoked(won: bool) -> Option<Self> {
        won.then_some(Self {
            action: "ap_token.revoke",
            target_type: "ap_token",
            path: "/ap",
        })
    }
}
