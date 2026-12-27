use superadmin::invitepages::{Status, presentation, status};

#[test]
fn pending_links_show_both_actions() {
    let view = presentation(Status::Pending);
    assert_eq!(view.label, "Pending");
    assert!(view.can_revoke);
    assert_eq!(view.closed_message, None);
}

#[test]
fn closed_links_replace_actions_with_the_matching_explanation() {
    for (status, label, message) in [
        (
            Status::Expired,
            "Expired",
            "This invite link has expired. Ask a super-admin to generate a new one.",
        ),
        (
            Status::Revoked,
            "Revoked",
            "This invite link has been revoked.",
        ),
        (
            Status::Used,
            "Used",
            "This invite has already been accepted.",
        ),
    ] {
        let view = presentation(status);
        assert_eq!(view.label, label);
        assert!(!view.can_revoke);
        assert_eq!(view.closed_message, Some(message));
    }
}

#[test]
fn revoked_links_stop_before_use_or_expiry_checks() {
    let mut reads = Vec::new();
    let result = status(
        &mut reads,
        |reads, field| {
            reads.push(field);
            Ok(true)
        },
        |_| Err("unexpected clock read"),
    );
    assert_eq!(result, Ok(Status::Revoked));
    assert_eq!(reads, ["revokedAt"]);
}

#[test]
fn used_links_stop_before_the_clock() {
    let mut reads = Vec::new();
    let result = status(
        &mut reads,
        |reads, field| {
            reads.push(field);
            Ok(field == "usedAt")
        },
        |_| Err("unexpected clock read"),
    );
    assert_eq!(result, Ok(Status::Used));
    assert_eq!(reads, ["revokedAt", "usedAt"]);
}

#[test]
fn unclaimed_links_stay_pending_through_the_deadline() {
    for (expires_at, expected) in [
        (99.0, Status::Expired),
        (100.0, Status::Pending),
        (101.0, Status::Pending),
        (f64::NAN, Status::Pending),
    ] {
        let result = status(
            &mut (),
            |_, _| Ok::<_, ()>(false),
            |_| Ok((100.0, expires_at)),
        );
        assert_eq!(result, Ok(expected));
    }
}

#[test]
fn a_failed_read_stops_the_decision_at_the_first_error() {
    for failure in ["revokedAt", "usedAt", "time"] {
        let result = status(
            &mut (),
            |_, name| {
                if name == failure {
                    Err(name)
                } else {
                    Ok(false)
                }
            },
            |_| Err("time"),
        );
        assert_eq!(result, Err(failure));
    }
}
