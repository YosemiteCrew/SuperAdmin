use crate::caseload::{STATUSES, TYPES};

pub const PATH: &str = "/privacy/requests";
pub const TARGET: &str = "data_request";
pub const CONFLICT: &str = "Someone else already updated this request. Its current status is shown below - review it and try again.";

pub fn midnight(day: &str) -> Option<String> {
    let valid = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    valid.then(|| format!("{day}T00:00:00.000Z"))
}

// Check the calendar round trip before reading the clock. Date normalizes
// overflows such as February 30 into the following month.
pub fn accepted_day<E>(
    day: &str,
    iso: &str,
    received: f64,
    next_midnight: impl FnOnce() -> Result<f64, E>,
) -> Result<bool, E> {
    if iso.get(..10) != Some(day) {
        return Ok(false);
    }
    Ok(received <= next_midnight()?)
}

pub fn validate_create<T>(
    valid_email: bool,
    kind: Option<&str>,
    received: Option<T>,
) -> Result<T, String> {
    if !valid_email {
        return Err("A valid subject email is required".into());
    }
    if !known(kind, TYPES) {
        let types = TYPES.iter().map(|(key, _)| *key).collect::<Vec<_>>();
        return Err(format!("type must be one of: {}", types.join(", ")));
    }
    received.ok_or_else(|| "Enter the date the request was received".into())
}

fn known(value: Option<&str>, choices: &[(&str, &str)]) -> bool {
    value.is_some_and(|v| choices.iter().any(|&(key, _)| key == v))
}

pub fn validate_update(
    has_id: bool,
    status: Option<&str>,
    expected: Option<&str>,
) -> Result<(), &'static str> {
    if !has_id {
        return Err("A request id is required");
    }
    if !known(status, STATUSES) || !known(expected, STATUSES) {
        return Err("Unknown status");
    }
    Ok(())
}

pub enum Write {
    Created,
    Updated,
    Stale,
}

impl Write {
    pub fn audit_action(&self) -> Result<&'static str, &'static str> {
        match self {
            Self::Created => Ok("privacy.request_create"),
            Self::Updated => Ok("privacy.request_update"),
            Self::Stale => Err(CONFLICT),
        }
    }
}
