use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Unavailable,
    Invalid,
    Broken,
    Partial,
    Verified,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Banner {
    pub state: State,
    pub title: &'static str,
    pub tone: &'static str,
    pub role: &'static str,
    pub located: bool,
}

pub fn banner<E>(mut read: impl FnMut(&str) -> Result<bool, E>) -> Result<Option<Banner>, E> {
    use State::*;
    let state = if read("read-failed")? {
        Unavailable
    } else if read("empty")? {
        return Ok(None);
    } else if read("invalid-record")? {
        Invalid
    } else if !read("ok")? {
        Broken
    } else if read("partial")? {
        Partial
    } else {
        Verified
    };
    let (tone, title) = match state {
        Unavailable => ("partial", "Integrity check unavailable"),
        Invalid | Broken => ("broken", "Audit log integrity check failed"),
        Partial => ("partial", "Audit log integrity verified"),
        Verified => ("ok", "Audit log integrity verified"),
    };
    let alert = matches!(state, Invalid | Broken);
    Ok(Some(Banner {
        state,
        title,
        tone,
        role: if alert { "alert" } else { "status" },
        located: alert && read("located")?,
    }))
}

pub const REASONS: [(&str, &str); 2] = [
    (
        "content-altered",
        "an entry was modified after it was recorded",
    ),
    (
        "head-unchained",
        "the newest entry carries no chain link while older entries do",
    ),
];
pub const MISSING: &str = "an entry is missing or out of order";

pub fn wording(partial: bool, singular: bool) -> &'static str {
    match (partial, singular) {
        (true, true) => "entry predates",
        (true, false) => "entries predate",
        (false, true) => "entry forms",
        (false, false) => "entries form",
    }
}

pub fn empty(timeline: bool, size: f64) -> Option<&'static str> {
    (size == 0.0).then_some(if timeline {
        "No recorded activity yet."
    } else {
        "No activity matches these filters."
    })
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub severity: Option<&'static str>,
    pub badge: bool,
    pub describe: bool,
}

pub fn row(level: Option<&str>, timeline: bool, show_target: bool) -> Row {
    let (severity, badge) = match level {
        None | Some("info") => (Some("info"), false),
        Some("warning") => (Some("warning"), true),
        Some("danger") => (Some("danger"), true),
        Some(_) => (None, false),
    };
    Row {
        severity,
        badge,
        describe: timeline && show_target,
    }
}
