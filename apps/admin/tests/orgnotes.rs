use serde_json::{Value, json};
use superadmin::orgnotes::{self, Kind, Query, Window};

fn materialize(query: Query<Value>) -> Value {
    match query {
        Query::Input(value) | Query::Fixed(value) => value,
        Query::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), materialize(value)))
                .collect(),
        ),
    }
}

#[test]
fn import_gates_and_marker_are_tenant_scoped() {
    let org = json!("Ω\0界");
    assert_eq!(
        materialize(orgnotes::lookup(org.clone())),
        json!({"where":{"orgId":org},"select":{"orgId":true}})
    );
    assert_eq!(orgnotes::check(org.clone(), true), None);
    assert_eq!(
        materialize(orgnotes::check(org.clone(), false).unwrap()),
        json!({"where":{"orgId":org},"select":{"id":true}})
    );
    assert_eq!(orgnotes::legacy_prefix(true), None);
    assert_eq!(
        orgnotes::legacy_prefix(false),
        Some("superadmin:org-notes:")
    );
    assert_eq!(
        materialize(orgnotes::mark(org.clone())),
        json!({"where":{"orgId":org},"create":{"orgId":org},"update":{}})
    );
}

#[test]
fn validation_short_circuits_in_source_order() {
    let expected = [
        ("id", Kind::Text),
        ("actorId", Kind::Text),
        ("actorEmail", Kind::Text),
        ("content", Kind::Text),
        ("at", Kind::Number),
    ];
    for end in 0..=expected.len() {
        let mut reads = Vec::new();
        let valid = orgnotes::valid(|key, kind| {
            reads.push((key, kind));
            Ok::<_, ()>(reads.len() <= end)
        })
        .unwrap();
        assert_eq!(valid, end == expected.len());
        assert_eq!(reads, &expected[..(end + 1).min(expected.len())]);
    }
    assert_eq!(orgnotes::valid(|k, _| Err(k)), Err("id"));
}

#[test]
fn batch_keeps_duplicates_and_skips_empty_imports() {
    assert!(!orgnotes::nonempty(0.0));
    assert!(orgnotes::nonempty(1.0));
    let data = json!([{"id":"a"},{"id":"a"},{"id":"b"}]);
    let query = orgnotes::batch(data.clone());
    assert_eq!(
        materialize(query),
        json!({"data":data,"skipDuplicates":true})
    );
}

#[test]
fn newest_and_stale_windows_share_tie_breaks() {
    for limit in [1, 50, 73] {
        let org = json!("tenant");
        let order = json!([{"at":"desc"},{"id":"desc"}]);
        let query = |which| materialize(orgnotes::window(org.clone(), json!(limit), which));
        assert_eq!(
            query(Window::Recent),
            json!({"where":{"orgId":org},"orderBy":order,"take":limit})
        );
        assert_eq!(
            query(Window::Stale),
            json!({"where":{"orgId":org},"orderBy":order,"skip":limit,"select":{"id":true}})
        );
    }
}

#[test]
fn create_reads_id_before_content_and_time_last() {
    let mut keys = vec![];
    let query = orgnotes::create(|key| {
        keys.push(key);
        Ok::<_, ()>(json!(keys.len()))
    })
    .unwrap();
    assert_eq!(
        keys,
        ["orgId", "id", "actorId", "actorEmail", "content", "at"]
    );
    assert_eq!(
        materialize(query),
        json!({"data":{"orgId":1,"id":2,"actorId":3,"actorEmail":4,"content":5,"at":6}})
    );
    for stop in keys {
        let mut last = None;
        let result = orgnotes::create(|key| {
            last = Some(key);
            if key == stop { Err(key) } else { Ok(()) }
        });
        assert_eq!(result, Err(stop));
        assert_eq!(last, Some(stop));
    }
}

#[test]
fn prune_only_ids_returned_by_the_stale_query() {
    assert!(!orgnotes::nonempty(0.0));
    assert!(orgnotes::nonempty(3.0));
    let ids = json!(["b", "a", "b"]);
    let query = orgnotes::deletion(ids.clone());
    assert_eq!(materialize(query), json!({"where":{"id":{"in":ids}}}));
}

#[test]
fn projection_reads_only_note_fields_in_order() {
    let mut keys = vec![];
    let fields = orgnotes::project(0, |key| {
        keys.push(key);
        Ok::<_, ()>(keys.len())
    })
    .unwrap();
    assert_eq!(keys, ["actorId", "actorEmail", "content", "at"]);
    assert_eq!(
        fields,
        [
            ("id", 0),
            ("actorId", 1),
            ("actorEmail", 2),
            ("content", 3),
            ("at", 4)
        ]
    );
    assert_eq!(orgnotes::project(0, Err), Err("actorId"));
}
