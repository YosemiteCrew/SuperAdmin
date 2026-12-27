#[path = "support/query.rs"]
mod query;
use query::materialize;
use serde_json::{Value, json};
use superadmin::ledger::{HISTORY, SUBJECT, UNSET, decision, project};
use superadmin::{ledger, query::Boundary};

#[test]
fn summary_fields_in_read_order() {
    let mut reads = Vec::new();
    let fields = project(SUBJECT, |key| {
        reads.push(key);
        Ok::<_, ()>(reads.len())
    })
    .unwrap();
    assert_eq!(reads, ["id", "consentId", "userId", "email", "updatedAt"]);
    assert_eq!(
        fields,
        [
            ("id", 1),
            ("consentId", 2),
            ("userId", 3),
            ("email", 4),
            ("updatedAt", 5)
        ]
    );
}

#[test]
fn history_keeps_nullable_and_utf16_values() {
    let fields = project(HISTORY, |key| {
        Ok::<_, ()>((key != "policyVersion").then_some([0xd800_u16]))
    })
    .unwrap();
    let value = Some([0xd800]);
    assert_eq!(
        fields,
        [
            ("id", value),
            ("category", value),
            ("granted", value),
            ("source", value),
            ("policyVersion", None),
            ("createdAt", value)
        ]
    );
}

#[test]
fn projection_stops_at_first_error() {
    let mut reads = Vec::new();
    let result = project(HISTORY, |key| {
        reads.push(key);
        if key == "category" { Err(key) } else { Ok(key) }
    });
    assert_eq!(result, Err("category"));
    assert_eq!(reads, ["id", "category"]);
}

#[test]
fn latest_returned_decision_wins_in_category_order() {
    let keys = ["second".to_owned(), "first".to_owned()];
    let mut state = [UNSET; 2];
    for (name, granted) in [("first", true), ("second", true), ("first", false)] {
        let (key, label) = decision(&keys, Some(name), || Ok::<_, ()>((name, granted)))
            .unwrap()
            .unwrap();
        state[keys.iter().position(|k| k == key).unwrap()] = label;
    }
    assert_eq!(state, ["granted", "withdrawn"]);
    assert_eq!(UNSET, "unset");
}

#[test]
fn unknown_categories_skip_decision_reads() {
    let keys = ["known".to_owned()];
    for category in [None, Some("Known"), Some("__proto__"), Some("")] {
        assert_eq!(
            decision::<(), _>(&keys, category, || Err("unexpected")),
            Ok(None)
        );
    }
}

#[test]
fn known_category_rereads_key_and_propagates_errors() {
    let keys = ["a".to_owned(), "b".to_owned()];
    assert_eq!(
        decision(&keys, Some("a"), || Ok::<_, ()>(("b", false))),
        Ok(Some(("b", "withdrawn")))
    );
    assert_eq!(
        decision::<(), _>(&keys, Some("b"), || Err("read")),
        Err("read")
    );
}

#[test]
fn register_bounds_use_the_updated_timestamp_and_subject_id() {
    let edge = Boundary {
        before: json!(42),
        at: json!(42),
        id: json!("last"),
    };
    let plan = ledger::subjects(Some(json!("t%_")), Some(edge));
    assert_eq!(
        materialize(plan),
        json!({
            "where": {"AND":[
              {"OR":[{"email":{"contains":"t%_","mode":"insensitive"}},{"consentId":{"contains":"t%_"}}]},
              {"OR":[{"updatedAt":{"lt":42}},{"updatedAt":42,"id":{"lt":"last"}}]}
            ]},
            "orderBy":[{"updatedAt":"desc"},{"id":"desc"}],
            "take":26
        })
    );
}

#[test]
fn the_first_page_has_no_search_or_cursor_by_default() {
    assert_eq!(
        materialize(ledger::subjects::<Value>(None, None)),
        json!({
            "where":{"AND":[{},{}]},
            "orderBy":[{"updatedAt":"desc"},{"id":"desc"}],
            "take":26
        })
    );
}

#[test]
fn groups_only_include_the_requested_subjects_and_latest_sequence() {
    let ids = json!(["b", "a"]);
    assert_eq!(
        materialize(ledger::latest(ids)),
        json!({
            "by":["subjectId","category"],
            "where":{"subjectId":{"in":["b","a"]}},
            "_max":{"seq":true}
        })
    );
}

#[test]
fn decisions_keep_zero_and_large_sequences_and_omit_missing_values() {
    let high = json!(i64::MAX);
    let query = ledger::decisions([None, Some(high.clone()), Some(json!(0)), None, Some(high)]);
    assert_eq!(
        materialize(query),
        json!({"where":{"seq":{"in":[i64::MAX,0,i64::MAX]}}})
    );
    for seqs in [vec![], vec![None, None]] {
        assert_eq!(materialize(ledger::decisions(seqs)), Value::Null);
    }
}

#[test]
fn detail_and_history_are_limited_to_the_selected_subject() {
    assert_eq!(
        materialize(ledger::subject(json!("chosen"))),
        json!({"where":{"id":"chosen"}})
    );
    assert_eq!(
        materialize(ledger::history(json!("chosen"))),
        json!({
            "where":{"subjectId":"chosen"},"orderBy":{"seq":"desc"},"take":500
        })
    );
}
