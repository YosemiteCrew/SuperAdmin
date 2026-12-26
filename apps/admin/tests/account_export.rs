use superadmin::account_export::{ADMIN_ROLE, actor_reference, audit_row};

#[test]
fn target_discloses_only_subject_label_and_role_after_common_fields() {
    let row = audit_row(true, Ok::<_, ()>, ADMIN_ROLE).unwrap();
    assert_eq!(
        row,
        [
            ("id", "id"),
            ("action", "action"),
            ("at", "at"),
            ("targetType", "targetType"),
            ("subjectLabel", "targetLabel"),
            ("performedBy", "super-admin"),
        ]
    );
}

#[test]
fn actor_never_reads_or_emits_target_identity() {
    let mut reads = Vec::new();
    let row = audit_row(
        false,
        |key| {
            reads.push(key);
            Ok::<_, ()>(key)
        },
        ADMIN_ROLE,
    )
    .unwrap();
    assert_eq!(reads, ["id", "action", "at", "targetType"]);
    assert_eq!(
        row,
        [
            ("id", "id"),
            ("action", "action"),
            ("at", "at"),
            ("targetType", "targetType")
        ]
    );
}

#[test]
fn failed_timestamp_stops_before_target_fields() {
    let mut reads = Vec::new();
    let row = audit_row(
        true,
        |key| {
            reads.push(key);
            if key == "at" {
                Err("invalid date")
            } else {
                Ok(key)
            }
        },
        ADMIN_ROLE,
    );
    assert_eq!(row, Err("invalid date"));
    assert_eq!(reads, ["id", "action", "at"]);
}

#[test]
fn incomplete_audit_rows_stop_at_the_first_unavailable_field() {
    let fields = ["id", "action", "at", "targetType", "targetLabel"];
    for (as_target, count) in [(false, 4), (true, 5)] {
        for missing in fields.into_iter().map(Some).chain([None]) {
            let mut reads = Vec::new();
            let result = audit_row(
                as_target,
                |key| {
                    reads.push(key);
                    if Some(key) == missing {
                        Err(key)
                    } else {
                        Ok(key)
                    }
                },
                ADMIN_ROLE,
            );
            if let Some(index) = fields[..count].iter().position(|&key| Some(key) == missing) {
                assert_eq!(result, Err(fields[index]));
                assert_eq!(reads, fields[..=index]);
            } else {
                // An unavailable target label must not block an actor's export.
                assert_eq!(reads, fields[..count]);
                let row = result.unwrap();
                if as_target {
                    assert_eq!(
                        &row[4..],
                        &[("subjectLabel", "targetLabel"), ("performedBy", ADMIN_ROLE)]
                    );
                } else {
                    assert_eq!(row.len(), 4);
                }
            }
        }
    }
}

#[test]
fn actor_suffix_is_exact_even_after_an_unpaired_surrogate() {
    for name in ["By", "approvedBy", "🦀By"] {
        let key = name.encode_utf16().collect::<Vec<_>>();
        assert!(actor_reference(&key, false));
        assert!(!actor_reference(&key, true));
    }
    assert!(actor_reference(&[0xd800, 66, 121], false));
    for name in ["", "by", "B", "By ", "writtenBY", "ByName", "__proto__"] {
        assert!(!actor_reference(
            &name.encode_utf16().collect::<Vec<_>>(),
            false
        ));
    }
}
