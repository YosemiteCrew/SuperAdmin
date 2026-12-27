pub mod cache;

use serde::Serialize;
use serde_json::{Value, json};

pub fn expired(age_ms: f64) -> bool {
    age_ms > 60_000.0
}

pub fn has_timestamp(millis: f64) -> bool {
    millis != 0.0 && !millis.is_nan()
}

pub fn signup<T, E>(
    total: T,
    present: bool,
    null: T,
    iso: impl FnOnce() -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    Ok(vec![
        ("totalUsers", total),
        ("latestSignupAt", if present { iso()? } else { null }),
    ])
}

#[derive(Serialize)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    headers: Value,
}

pub fn success() -> Settings {
    Settings {
        status: None,
        headers: json!({"Cache-Control": "public, max-age=30, stale-while-revalidate=60"}),
    }
}

pub fn unavailable() -> (Value, Settings) {
    (
        json!({"error": "unavailable"}),
        Settings {
            status: Some(503),
            headers: json!({"Cache-Control": "no-store"}),
        },
    )
}
