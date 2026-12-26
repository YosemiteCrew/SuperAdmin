use superadmin::consentwrite::{self as store, Field::*, Write::*};

#[test]
fn activity_precedes_one_optional_fill_and_one_batch() {
    assert_eq!(store::writes(false, false), [Activity, Append]);
    for (user_id, email) in [(false, true), (true, false), (true, true)] {
        assert_eq!(
            store::writes(user_id, email),
            [Activity, Fill { user_id, email }, Append]
        );
    }
}

#[test]
fn activity_updates_only_the_clock() {
    assert_eq!(
        store::activity(),
        Object(vec![
            ("where", Object(vec![("consentId", Value("consentId"))])),
            (
                "create",
                Object(vec![
                    ("consentId", Value("consentId")),
                    ("userId", Nullable("userId")),
                    ("email", Nullable("email")),
                ])
            ),
            ("update", Object(vec![("updatedAt", Value("updatedAt"))])),
        ])
    );
}

#[test]
fn both_guards_must_match_even_when_only_one_value_is_supplied() {
    for (user, email) in [(true, false), (false, true), (true, true)] {
        let guard = |key: &'static str, present| {
            let empty = Object(vec![(key, Null)]);
            if !present {
                return empty;
            }
            let equal = Object(vec![(key, Object(vec![("equals", Value(key))]))]);
            Object(vec![("OR", List(vec![empty, equal]))])
        };
        let data = match (user, email) {
            (true, true) => vec![("userId", Value("userId")), ("email", Value("email"))],
            (true, false) => vec![("userId", Value("userId"))],
            _ => vec![("email", Value("email"))],
        };
        assert_eq!(
            store::fill(user, email),
            Object(vec![
                (
                    "where",
                    Object(vec![
                        ("consentId", Object(vec![("equals", Value("consentId"))])),
                        (
                            "AND",
                            List(vec![guard("userId", user), guard("email", email)])
                        ),
                    ])
                ),
                ("data", Object(data)),
            ])
        );
    }
}

#[test]
fn append_projects_decision_fields_without_a_sequence() {
    assert_eq!(
        store::event(),
        Object(vec![
            ("subjectId", Value("subjectId")),
            ("category", Value("category")),
            ("granted", Value("granted")),
            ("source", Value("source")),
            ("policyVersion", Nullable("policyVersion")),
            ("userAgent", Nullable("userAgent")),
        ])
    );
}
