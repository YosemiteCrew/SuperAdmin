pub const LIMIT: usize = 250;

pub fn history(size: usize, limit: f64) -> (bool, usize) {
    let length = size as f64 + 1.0;
    let end = limit.trunc();
    let count = if end < 0.0 { length + end } else { end }.clamp(0.0, length) as usize;
    (count > 0, count.saturating_sub(1))
}

pub fn valid<E>(
    kind: &str,
    mut field: impl FnMut(&str, &str) -> Result<bool, E>,
) -> Result<bool, E> {
    Ok(kind == "object"
        && field("id", "string")?
        && field("action", "string")?
        && field("action", "known")?
        && field("actorId", "string")?
        && field("actorEmail", "string")?
        && field("targetType", "string")?
        && field("targetType", "known")?
        && field("targetId", "string")?
        && field("at", "number")?)
}

pub const RESOLVERS: [(&str, &str); 6] = [
    ("contact.status_change", "contact"),
    ("privacy.request_update", "status"),
    ("privacy.request_create", "request"),
    ("privacy.subject_export", "request"),
    ("privacy.subject_erase_authorize", "request"),
    ("privacy.subject_erase", "request"),
];

pub fn present<E>(describe: bool, mut step: impl FnMut(&str) -> Result<bool, E>) -> Result<(), E> {
    if describe {
        if !step("label")? {
            step("action")?;
        }
        step("prefix")?;
    }
    if !step("trim")? {
        step("targetId")?;
    }
    if !step("resolve")? {
        step("raw")?;
    }
    Ok(())
}
