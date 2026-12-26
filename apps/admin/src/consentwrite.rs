//! Ordered consent writes. Values are resolved by the storage adapter.
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Write {
    Activity,
    Fill { user_id: bool, email: bool },
    Append,
}

pub fn writes(user_id: bool, email: bool) -> Vec<Write> {
    let mut steps = vec![Write::Activity];
    if user_id || email {
        steps.push(Write::Fill { user_id, email });
    }
    steps.push(Write::Append);
    steps
}

#[derive(Debug, PartialEq, Eq)]
pub enum Field {
    Value(&'static str),
    Nullable(&'static str),
    Null,
    Object(Vec<(&'static str, Field)>),
    List(Vec<Field>),
}

use Field::{List, Null, Nullable, Object, Value};

pub fn activity() -> Field {
    Object(vec![
        ("where", Object(vec![("consentId", Value("consentId"))])),
        (
            "create",
            Object(vec![
                ("consentId", Value("consentId")),
                ("userId", Nullable("userId")),
                ("email", Nullable("email")),
            ]),
        ),
        ("update", Object(vec![("updatedAt", Value("updatedAt"))])),
    ])
}

fn equals(name: &'static str) -> Field {
    Object(vec![("equals", Value(name))])
}

pub fn fill(user_id: bool, email: bool) -> Field {
    let mut guards = Vec::new();
    let mut data = Vec::new();
    for (name, supplied) in [("userId", user_id), ("email", email)] {
        let absent = Object(vec![(name, Null)]);
        if supplied {
            let same = Object(vec![(name, equals(name))]);
            guards.push(Object(vec![("OR", List(vec![absent, same]))]));
            data.push((name, Value(name)));
        } else {
            guards.push(absent);
        }
    }
    Object(vec![
        (
            "where",
            Object(vec![
                ("consentId", equals("consentId")),
                ("AND", List(guards)),
            ]),
        ),
        ("data", Object(data)),
    ])
}

pub fn event() -> Field {
    Object(vec![
        ("subjectId", Value("subjectId")),
        ("category", Value("category")),
        ("granted", Value("granted")),
        ("source", Value("source")),
        ("policyVersion", Nullable("policyVersion")),
        ("userAgent", Nullable("userAgent")),
    ])
}
