use serde::Serialize;

pub const CATEGORIES: [&str; 2] = ["analytics", "marketing"];
pub const LABELS: [&str; 2] = ["Analytics", "Marketing"];
pub const REGISTER: &str = "/consent";

pub fn search_bounds(units: &[u16]) -> (usize, usize) {
    let content = |unit: &u16| !char::from_u32(u32::from(*unit)).is_some_and(crate::js_space);
    match units.iter().position(content) {
        Some(start) => (
            start,
            units.iter().rposition(content).map_or(start, |i| i + 1),
        ),
        None => (0, 0),
    }
}

pub fn next_prefix(encoded: &str) -> String {
    if encoded.is_empty() {
        format!("{REGISTER}?cursor=")
    } else {
        format!("{REGISTER}?search={encoded}&cursor=")
    }
}

#[derive(Serialize)]
pub struct Empty {
    pub before: &'static str,
    pub after: &'static str,
}

pub fn empty(size: f64, searching: bool) -> Option<Empty> {
    if size != 0.0 {
        return None;
    }
    Some(if searching {
        Empty {
            before: "No consent records matched “",
            after: "”.",
        }
    } else {
        Empty {
            before: "No consent recorded yet.",
            after: "",
        }
    })
}

pub fn truncate_at(size: f64, compact: bool) -> Option<usize> {
    let limit = if compact { 12 } else { 20 };
    (size > limit as f64).then_some(limit)
}

/// Each x marks one UTF-16 code unit of a word, including whitespace.
pub fn initials(mask: &str) -> Vec<usize> {
    let mut offsets = mask
        .match_indices('x')
        .map(|(i, _)| i)
        .filter(|&i| i == 0 || mask.as_bytes()[i - 1] != b'x');
    match (offsets.next(), offsets.next()) {
        (Some(a), Some(b)) => vec![a, b],
        _ => (0..mask.len().min(2)).collect(),
    }
}

pub fn suffix(size: f64) -> &'static str {
    if size == 1.0 { "" } else { "s" }
}

pub fn no_events(size: f64) -> bool {
    size == 0.0
}

pub fn decision(granted: bool) -> &'static str {
    if granted { "granted" } else { "withdrawn" }
}
