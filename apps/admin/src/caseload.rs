#[derive(Debug, PartialEq)]
pub enum Argument<T> {
    Value(T),
    Null,
    Object(Vec<(&'static str, Argument<T>)>),
    OpenStatuses,
}

use Argument::{Null, Object, OpenStatuses, Value};

pub const TYPES: &[(&str, &str)] = &[
    ("access", "Access"),
    ("erasure", "Erasure"),
    ("rectification", "Rectification"),
    ("objection", "Objection"),
];
pub const STATUSES: &[(&str, &str)] = &[
    ("received", "Received"),
    ("in_progress", "In progress"),
    ("fulfilled", "Fulfilled"),
    ("rejected", "Rejected"),
];

pub const OPEN: [&str; 2] = ["received", "in_progress"];

pub fn create<T>(email: T, kind: T, notes: Option<T>, received: T, due: T) -> Argument<T> {
    Object(vec![(
        "data",
        Object(vec![
            ("subjectEmail", Value(email)),
            ("type", Value(kind)),
            ("notes", notes.map_or(Null, Value)),
            ("receivedAt", Value(received)),
            ("dueAt", Value(due)),
        ]),
    )])
}

pub fn lookup<T>(id: T) -> Argument<T> {
    Object(vec![("where", Object(vec![("id", Value(id))]))])
}

pub fn transition<T>(
    requested: &str,
    now: T,
    id: T,
    expected: T,
    status: T,
    handler: T,
) -> Argument<T> {
    let equals = |value| Object(vec![("equals", Value(value))]);
    let fulfilled = if requested == "fulfilled" {
        Value(now)
    } else {
        Null
    };
    Object(vec![
        (
            "where",
            Object(vec![("id", equals(id)), ("status", equals(expected))]),
        ),
        (
            "data",
            Object(vec![
                ("status", Value(status)),
                ("handledBy", Value(handler)),
                ("fulfilledAt", fulfilled),
            ]),
        ),
    ])
}

pub fn applied(count: f64) -> bool {
    count > 0.0
}

pub fn known_status(status: &str) -> bool {
    OPEN.contains(&status) || matches!(status, "fulfilled" | "rejected")
}

pub fn counts<T>(now: T) -> [Option<Argument<T>>; 3] {
    let open = || ("status", Object(vec![("in", OpenStatuses)]));
    let filter = |fields| Some(Object(vec![("where", Object(fields))]));
    [
        None,
        filter(vec![open()]),
        filter(vec![open(), ("dueAt", Object(vec![("lt", Value(now))]))]),
    ]
}
