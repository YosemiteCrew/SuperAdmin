pub use crate::query::Boundary;
use crate::query::{
    Query::{self, Fixed, Input, Object},
    page_filter,
};
use serde_json::{Value, json};

const PAGE_SIZE: usize = 25;

pub const TAKE: usize = PAGE_SIZE + 1;

fn lookup<T>(id: T, select: Value) -> Query<T> {
    Object(vec![
        ("where", Object(vec![("id", Input(id))])),
        ("select", Fixed(select)),
    ])
}

pub fn email<T>(id: T) -> Query<T> {
    lookup(id, json!({"lead": {"select": {"email": true}}}))
}

pub fn group_counts<T>() -> Query<T> {
    Object(vec![
        ("by", Fixed(json!(["status"]))),
        ("_count", Fixed(json!({"_all":true}))),
    ])
}

pub fn plan<T>(status: Option<T>, cursor: Option<T>) -> Query<T> {
    let choice = status.map_or_else(|| Fixed(json!({"not":"spam"})), Input);
    let bookmark = match cursor {
        Some(id) => lookup(id, json!({"createdAt":true})),
        None => Fixed(Value::Null),
    };
    Object(vec![
        ("filter", Object(vec![("status", choice)])),
        ("bookmark", bookmark),
    ])
}

pub fn page_query<T>(filter: T, cursor: Option<Boundary<T>>) -> Query<T> {
    Object(vec![
        ("where", page_filter("createdAt", Input(filter), cursor)),
        ("include", Fixed(json!({"lead":true}))),
        (
            "orderBy",
            Fixed(json!([{"createdAt":"desc"},{"id":"desc"}])),
        ),
        ("take", Fixed(json!(TAKE))),
    ])
}

pub fn fallback(rows: usize, resolved: bool) -> bool {
    rows == 0 && resolved
}

pub fn page_end(rows: usize) -> Option<usize> {
    (rows > PAGE_SIZE).then_some(PAGE_SIZE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Request,
    Lead,
    Status,
}

pub const FIELDS: [(&str, Source); 12] = [
    ("id", Source::Request),
    ("email", Source::Lead),
    ("name", Source::Lead),
    ("company", Source::Lead),
    ("phone", Source::Lead),
    ("subject", Source::Request),
    ("message", Source::Request),
    ("sourceUrl", Source::Request),
    ("status", Source::Status),
    ("newsletterConsent", Source::Lead),
    ("consentAt", Source::Lead),
    ("createdAt", Source::Request),
];

pub fn status_index<S: PartialEq>(statuses: &[S], value: &S) -> Option<usize> {
    statuses.iter().position(|status| status == value)
}

pub fn counts<T: Copy>(
    size: usize,
    zero: T,
    groups: impl IntoIterator<Item = (usize, T)>,
) -> Vec<T> {
    let mut totals = vec![zero; size];
    for (index, count) in groups {
        totals[index] = count;
    }
    totals
}
