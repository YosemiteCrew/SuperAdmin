use superadmin::auditdownload::{Cell, Filter, query, row};

#[test]
fn unpaged_bounds() {
    let mut order = Vec::new();
    let fields = query(|key, filter| {
        order.push(key);
        Ok::<_, ()>(filter)
    })
    .unwrap();
    assert_eq!(order, ["action", "search", "from", "to"]);
    assert_eq!(
        fields,
        [
            ("action", Filter::Action),
            ("search", Filter::Search),
            ("from", Filter::Date("start")),
            ("to", Filter::Date("end")),
        ]
    );
}

#[test]
fn parse_failure_stops_before_end() {
    let mut order = Vec::new();
    let result = query(|key, _| {
        order.push(key);
        if key == "from" { Err(7) } else { Ok(()) }
    });
    assert_eq!(result, Err(7));
    assert_eq!(order, ["action", "search", "from"]);
}

#[test]
fn resolved_label_and_column_order() {
    let mut reads = Vec::new();
    let fields = row(
        &mut reads,
        |reads, cell| {
            let value = match cell {
                Cell::Timestamp => "iso",
                Cell::ActionLabel => "",
                Cell::Field(key) => key,
            };
            reads.push(value);
            Ok::<_, ()>(value)
        },
        |_, _| false,
        "",
    )
    .unwrap();
    assert_eq!(
        fields,
        [
            "iso",
            "",
            "actorEmail",
            "targetType",
            "targetLabel",
            "targetId"
        ]
    );
    assert_eq!(reads, fields);
}

#[test]
fn missing_labels_have_distinct_defaults() {
    let fields = row(
        &mut (),
        |_, cell| {
            Ok::<_, ()>(match cell {
                Cell::Timestamp => "iso",
                Cell::ActionLabel | Cell::Field("targetLabel") => "missing",
                Cell::Field(key) => key,
            })
        },
        |_, value| *value == "missing",
        "",
    )
    .unwrap();
    assert_eq!(fields[1], "action");
    assert_eq!(fields[4], "");
}

#[test]
fn invalid_timestamp_stops_projection() {
    let mut reads = Vec::new();
    let result = row(
        &mut reads,
        |reads, cell| {
            reads.push(cell);
            Err("invalid")
        },
        |_, _| false,
        "",
    );
    assert_eq!(result, Err("invalid"));
    assert_eq!(reads, [Cell::Timestamp]);
}
