use superadmin::history::{Projection, project};

#[test]
fn stored_row_reads_label_twice_and_converts_time_before_chain_fields() {
    let mut reads = Vec::new();
    let fields = project(
        &mut reads,
        Projection::Stored,
        |reads, key| {
            let repeated = reads.last() == Some(&key);
            reads.push(key);
            Ok::<_, ()>(if repeated { "label" } else { key })
        },
        |_, value| Ok(value == "targetLabel"),
        |reads, at| {
            assert_eq!(at, "at");
            reads.push("getTime");
            Ok("milliseconds")
        },
    )
    .unwrap();
    assert_eq!(
        fields,
        [
            ("id", "id"),
            ("action", "action"),
            ("actorId", "actorId"),
            ("actorEmail", "actorEmail"),
            ("targetType", "targetType"),
            ("targetId", "targetId"),
            ("targetLabel", "label"),
            ("at", "milliseconds"),
            ("prevHash", "prevHash"),
            ("hash", "hash")
        ]
    );
    assert_eq!(
        reads,
        [
            "id",
            "action",
            "actorId",
            "actorEmail",
            "targetType",
            "targetId",
            "targetLabel",
            "targetLabel",
            "at",
            "getTime",
            "prevHash",
            "hash"
        ]
    );
}

#[test]
fn public_list_omits_empty_labels_and_never_reads_chain_fields() {
    let events = ["first", "second"].map(|id| {
        project(
            &mut (),
            Projection::Public,
            |_, key| match key {
                "prevHash" | "hash" => Err("unexpected read"),
                "id" => Ok(id),
                "targetLabel" => Ok(if id == "first" { "" } else { "visible" }),
                _ => Ok(key),
            },
            |_, value| Ok(!value.is_empty()),
            |_, _| Err("unexpected conversion"),
        )
        .unwrap()
    });
    let common = [
        ("action", "action"),
        ("actorId", "actorId"),
        ("actorEmail", "actorEmail"),
        ("targetType", "targetType"),
        ("targetId", "targetId"),
    ];
    assert_eq!(
        events[0],
        [&[("id", "first")][..], &common, &[("at", "at")]].concat()
    );
    assert_eq!(
        events[1],
        [
            &[("id", "second")][..],
            &common,
            &[("targetLabel", "visible"), ("at", "at")]
        ]
        .concat()
    );
}

#[test]
fn failed_time_conversion_stops_at_the_timestamp() {
    let mut reads = Vec::new();
    let result = project(
        &mut reads,
        Projection::Stored,
        |reads, key| {
            reads.push(key);
            Ok(key)
        },
        |_, _| Ok(false),
        |_, _| Err("conversion failed"),
    );
    assert_eq!(result, Err("conversion failed"));
    assert_eq!(reads.last(), Some(&"at"));
    assert_eq!(reads.len(), 8);
}
