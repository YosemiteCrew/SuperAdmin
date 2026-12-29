use std::collections::HashMap;
use std::ops::Range;

pub const HISTORY_LIMIT: usize = 50;

#[derive(Debug, PartialEq)]
pub struct Draft {
    pub subject: Range<usize>,
    pub body: Range<usize>,
    pub preview_end: usize,
}

fn text(units: &[u16], minimum: usize) -> Option<Range<usize>> {
    let space = |unit: &u16| char::from_u32(u32::from(*unit)).is_some_and(crate::js_space);
    let start = units.iter().position(|u| !space(u))?;
    let end = units.iter().rposition(|u| !space(u))? + 1;
    (end - start >= minimum).then_some(start..end)
}

pub fn draft(subject: &[u16], body: &[u16], audience: &str) -> Result<Draft, &'static str> {
    let subject = text(subject, 3).ok_or("Subject must be at least 3 characters.")?;
    let body = text(body, 10).ok_or("Body must be at least 10 characters.")?;
    if !matches!(audience, "all" | "admins") {
        return Err("Invalid audience selection.");
    }
    Ok(Draft {
        subject,
        preview_end: body.start + body.len().min(120),
        body,
    })
}

pub fn recipient_error(count: Option<u32>) -> Option<&'static str> {
    match count {
        None => Some("Failed to fetch recipient list."),
        Some(0) => Some("No recipients found for the selected audience."),
        Some(_) => None,
    }
}

// A replacement keeps the first insertion position, as in a JavaScript Map.
// The caller supplies legacy history first so a durable record wins on collision.
pub fn merge<T>(rows: impl IntoIterator<Item = (Vec<u16>, T)>) -> Vec<T> {
    let mut positions = HashMap::new();
    let mut merged = Vec::new();
    for (id, row) in rows {
        if let Some(&index) = positions.get(&id) {
            merged[index] = row;
        } else {
            positions.insert(id, merged.len());
            merged.push(row);
        }
    }
    merged
}
