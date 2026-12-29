use superadmin::caseload::{
    Argument::{Null, Object, OpenStatuses, Value},
    OPEN, applied, counts, create, known_status, lookup, transition,
};

#[test]
fn creation_uses_the_supplied_times_and_nullable_notes() {
    for notes in [None, Some("𝄞"), Some("0")] {
        assert_eq!(
            create("é", "access", notes, "received", "due"),
            Object(vec![(
                "data",
                Object(vec![
                    ("subjectEmail", Value("é")),
                    ("type", Value("access")),
                    ("notes", notes.map_or(Null, Value)),
                    ("receivedAt", Value("received")),
                    ("dueAt", Value("due")),
                ])
            )])
        );
    }
}

#[test]
fn lookup_is_by_id_alone() {
    assert_eq!(
        lookup("例"),
        Object(vec![("where", Object(vec![("id", Value("例"))]))])
    );
}

#[test]
fn transitions_guard_both_keys_and_clear_completion_when_reopened() {
    for (from, to, timestamp) in [
        ("received", "fulfilled", Value("now")),
        ("fulfilled", "fulfilled", Value("now")),
        ("fulfilled", "in_progress", Null),
        ("fulfilled", "received", Null),
        ("received", "rejected", Null),
        ("received", "received", Null),
    ] {
        assert_eq!(
            transition(to, "now", "id", from, to, "handler"),
            Object(vec![
                (
                    "where",
                    Object(vec![
                        ("id", Object(vec![("equals", Value("id"))])),
                        ("status", Object(vec![("equals", Value(from))])),
                    ])
                ),
                (
                    "data",
                    Object(vec![
                        ("status", Value(to)),
                        ("handledBy", Value("handler")),
                        ("fulfilledAt", timestamp),
                    ])
                ),
            ])
        );
    }
}

#[test]
fn only_positive_counts_finish_without_a_read() {
    for count in [0.0, -1.0, f64::NAN] {
        assert!(!applied(count));
    }
    assert!(applied(1.0));
    assert!(applied(2.0));
}

#[test]
fn conflicting_rows_require_an_exact_status() {
    for status in ["received", "in_progress", "fulfilled", "rejected"] {
        assert!(known_status(status));
    }
    for status in ["", "unknown", "Fulfilled", "rejected ", "Ｒeceived"] {
        assert!(!known_status(status));
    }
}

#[test]
fn counts_are_unfiltered_then_open_then_strictly_overdue() {
    assert_eq!(OPEN, ["received", "in_progress"]);
    let status = ("status", Object(vec![("in", OpenStatuses)]));
    assert_eq!(
        counts("now"),
        [
            None,
            Some(Object(vec![("where", Object(vec![status]))])),
            Some(Object(vec![(
                "where",
                Object(vec![
                    ("status", Object(vec![("in", OpenStatuses)])),
                    ("dueAt", Object(vec![("lt", Value("now"))])),
                ])
            )])),
        ]
    );
}
