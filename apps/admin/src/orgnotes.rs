pub use crate::query::Query;
use serde_json::json;

#[derive(serde::Serialize)]
pub struct Limits {
    pub history: i64,
    pub characters: usize,
}

pub const LIMITS: Limits = Limits {
    history: 50,
    characters: 2_000,
};

const PREFIX: &str = "superadmin:org-notes:";
const FIELDS: [&str; 4] = ["id", "actorId", "actorEmail", "content"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Number,
}

pub fn valid<E>(mut matches: impl FnMut(&'static str, Kind) -> Result<bool, E>) -> Result<bool, E> {
    for key in FIELDS {
        if !matches(key, Kind::Text)? {
            return Ok(false);
        }
    }
    matches("at", Kind::Number)
}

use Query::{Fixed, Input, Object};

fn scope<T>(org: T) -> Query<T> {
    Object(vec![("orgId", Input(org))])
}

pub fn lookup<T>(org: T) -> Query<T> {
    Object(vec![
        ("where", scope(org)),
        ("select", Fixed(json!({"orgId": true}))),
    ])
}

pub fn check<T>(org: T, imported: bool) -> Option<Query<T>> {
    (!imported).then(|| {
        Object(vec![
            ("where", scope(org)),
            ("select", Fixed(json!({"id":true}))),
        ])
    })
}

pub fn legacy_prefix(has_rows: bool) -> Option<&'static str> {
    (!has_rows).then_some(PREFIX)
}

pub fn nonempty(length: f64) -> bool {
    length > 0.0
}

pub fn batch<T>(rows: T) -> Query<T> {
    Object(vec![
        ("data", Input(rows)),
        ("skipDuplicates", Fixed(json!(true))),
    ])
}

pub fn mark<T: Clone>(org: T) -> Query<T> {
    Object(vec![
        ("where", scope(org.clone())),
        ("create", scope(org)),
        ("update", Object(vec![])),
    ])
}

#[derive(Clone, Copy)]
pub enum Window {
    Recent,
    Stale,
}

pub fn window<T>(org: T, limit: T, window: Window) -> Query<T> {
    let mut fields = vec![
        ("where", scope(org)),
        ("orderBy", Fixed(json!([{"at":"desc"},{"id":"desc"}]))),
    ];
    match window {
        Window::Recent => fields.push(("take", Input(limit))),
        Window::Stale => {
            fields.push(("skip", Input(limit)));
            fields.push(("select", Fixed(json!({"id":true}))));
        }
    }
    Object(fields)
}

pub fn project<T, E>(
    id: T,
    mut read: impl FnMut(&'static str) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    let mut fields = vec![("id", id)];
    for key in ["actorId", "actorEmail", "content", "at"] {
        fields.push((key, read(key)?));
    }
    Ok(fields)
}

pub fn create<T, E>(mut read: impl FnMut(&'static str) -> Result<T, E>) -> Result<Query<T>, E> {
    let mut data = Vec::new();
    for key in ["orgId", "id", "actorId", "actorEmail", "content", "at"] {
        data.push((key, Input(read(key)?)));
    }
    Ok(Object(vec![("data", Object(data))]))
}

pub fn deletion<T>(ids: T) -> Query<T> {
    let filter = Object(vec![("in", Input(ids))]);
    Object(vec![("where", Object(vec![("id", filter)]))])
}
