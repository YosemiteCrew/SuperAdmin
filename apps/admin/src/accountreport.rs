//! Account export sections and disclosure order.
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    sections: [&'static str; 4],
    audit_limit: u32,
    audit_order: [&'static str; 2],
}

pub fn report(present: bool) -> Option<Report> {
    present.then_some(Report {
        sections: ["metadata", "roles", "activeSessionCount", "auditTrail"],
        audit_limit: 250,
        audit_order: ["asTarget", "asActor"],
    })
}

/// Labels are local to one collection. Return positions in encounter order.
pub fn first_methods(labels: &[u32]) -> Vec<usize> {
    let mut seen = HashSet::new();
    labels
        .iter()
        .enumerate()
        .filter_map(|(index, label)| seen.insert(label).then_some(index))
        .collect()
}

#[derive(Serialize)]
pub struct SectionFailure {
    error: &'static str,
}

pub fn unreadable() -> SectionFailure {
    SectionFailure {
        error: "This section could not be read at export time.",
    }
}
