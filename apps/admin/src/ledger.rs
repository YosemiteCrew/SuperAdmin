use crate::query::{
    Boundary,
    Query::{self, Fixed, Input, List, Object},
    page_filter,
};
use serde_json::{Value, json};

pub const SUBJECT: &[&str] = &["id", "consentId", "userId", "email", "updatedAt"];
pub const HISTORY: &[&str] = &[
    "id",
    "category",
    "granted",
    "source",
    "policyVersion",
    "createdAt",
];
pub const UNSET: &str = "unset";

pub fn project<T, E>(
    keys: &'static [&'static str],
    mut read: impl FnMut(&'static str) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    keys.iter().map(|&key| Ok((key, read(key)?))).collect()
}

pub fn decision<K, E>(
    categories: &[String],
    category: Option<&str>,
    read: impl FnOnce() -> Result<(K, bool), E>,
) -> Result<Option<(K, &'static str)>, E> {
    if categories.iter().any(|key| Some(key.as_str()) == category) {
        let (key, granted) = read()?;
        Ok(Some((key, if granted { "granted" } else { "withdrawn" })))
    } else {
        Ok(None)
    }
}

fn search_filter<T: Clone>(search: Option<T>) -> Query<T> {
    let Some(value) = search else {
        return Object(vec![]);
    };
    let email = Object(vec![
        ("contains", Input(value.clone())),
        ("mode", Fixed(json!("insensitive"))),
    ]);
    let id = Object(vec![("contains", Input(value))]);
    let alternatives = List(vec![
        Object(vec![("email", email)]),
        Object(vec![("consentId", id)]),
    ]);
    Object(vec![("OR", alternatives)])
}

pub fn subjects<T: Clone>(search: Option<T>, cursor: Option<Boundary<T>>) -> Query<T> {
    Object(vec![
        (
            "where",
            page_filter("updatedAt", search_filter(search), cursor),
        ),
        (
            "orderBy",
            Fixed(json!([{"updatedAt":"desc"},{"id":"desc"}])),
        ),
        ("take", Fixed(json!(crate::inbox::TAKE))),
    ])
}

pub fn subject<T>(id: T) -> Query<T> {
    Object(vec![("where", Object(vec![("id", Input(id))]))])
}

pub fn history<T>(id: T) -> Query<T> {
    Object(vec![
        ("where", Object(vec![("subjectId", Input(id))])),
        ("orderBy", Fixed(json!({"seq": "desc"}))),
        ("take", Fixed(json!(500))),
    ])
}

fn included<T>(key: &'static str, values: Query<T>) -> Query<T> {
    Object(vec![(key, Object(vec![("in", values)]))])
}

pub fn latest<T>(ids: T) -> Query<T> {
    Object(vec![
        ("by", Fixed(json!(["subjectId", "category"]))),
        ("where", included("subjectId", Input(ids))),
        ("_max", Fixed(json!({"seq":true}))),
    ])
}

pub fn decisions<T>(sequences: impl IntoIterator<Item = Option<T>>) -> Query<T> {
    let values: Vec<_> = sequences.into_iter().flatten().map(Input).collect();
    if values.is_empty() {
        return Fixed(Value::Null);
    }
    Object(vec![("where", included("seq", List(values)))])
}
