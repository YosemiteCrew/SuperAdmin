use superadmin::leadstatus::{CONFLICT, Change, PATH, applied};

fn change() -> Change<&'static str> {
    Change {
        id: "request",
        actor: "actor",
        status: "in_progress",
        expected: "new",
    }
}

#[test]
fn validation_stops_at_the_first_invalid_field() {
    for (has_id, rejected, expected, reads) in [
        (false, "", Some("Invalid request id."), vec![]),
        (
            true,
            "in_progress",
            Some("Invalid status."),
            vec!["in_progress"],
        ),
        (
            true,
            "new",
            Some("Invalid status."),
            vec!["in_progress", "new"],
        ),
        (true, "", None, vec!["in_progress", "new"]),
    ] {
        let mut seen = Vec::new();
        let result = change().validate(has_id, |value| {
            seen.push(value);
            Ok::<_, ()>(value != rejected)
        });
        assert_eq!(result, Ok(expected));
        assert_eq!(seen, reads);
    }
}

#[test]
fn a_failed_status_check_never_yields_a_write() {
    for field in ["in_progress", "new"] {
        let result = change().validate(true, |v| if v == field { Err(v) } else { Ok(true) });
        assert_eq!(result, Err(field));
    }
}

#[test]
fn a_change_matches_the_prior_status_and_records_the_new_status() {
    let update = change();
    assert_eq!(update.conditions(), [("id", "request"), ("status", "new")]);
    assert_eq!(
        update.updates(),
        [("status", "in_progress"), ("handledBy", "actor")]
    );
    assert_eq!(
        update.event("contact.status_change", "contact_request"),
        [
            ("action", "contact.status_change"),
            ("actorId", "actor"),
            ("targetType", "contact_request"),
            ("targetId", "request"),
            ("targetLabel", "in_progress"),
        ]
    );
    assert_eq!(PATH, "/crm/requests");
}

#[test]
fn only_a_positive_write_count_is_a_success() {
    for count in [-1.0, -0.0, 0.0, f64::NAN] {
        assert!(!applied(count));
    }
    for count in [1.0, 2.0] {
        assert!(applied(count));
    }
    assert_eq!(
        CONFLICT,
        "Someone else already updated this request. Its current status is shown below - review it and try again."
    );
}
