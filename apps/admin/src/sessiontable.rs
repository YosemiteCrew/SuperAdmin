use serde::Serialize;

pub fn revoke_all(count: f64, show: bool) -> Option<&'static str> {
    (count > 0.0 && show).then_some("Revoke all")
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Body {
    Empty {
        message: &'static str,
    },
    Table {
        columns: [&'static str; 5],
        prefix: usize,
        suffix: &'static str,
        revoke: &'static str,
    },
}

pub fn body(count: f64) -> Body {
    if count == 0.0 {
        Body::Empty {
            message: "No active sessions.",
        }
    } else {
        Body::Table {
            columns: [
                "Session handle",
                "Tenant",
                "Created",
                "Expires in",
                "Actions",
            ],
            prefix: 16,
            suffix: "…",
            revoke: "Revoke",
        }
    }
}

pub fn expiry<E>(
    remaining_ms: f64,
    number: impl FnOnce(f64) -> Result<String, E>,
) -> Result<String, E> {
    if remaining_ms <= 0.0 {
        return Ok("expired".into());
    }
    let hours = (remaining_ms / 3_600_000.0).floor();
    let (amount, unit) = if hours < 1.0 {
        ((remaining_ms / 60_000.0).floor(), "min")
    } else if hours < 48.0 {
        (hours, "hr")
    } else {
        ((hours / 24.0).floor(), "days")
    };
    Ok(format!("{} {unit}", number(amount)?))
}
