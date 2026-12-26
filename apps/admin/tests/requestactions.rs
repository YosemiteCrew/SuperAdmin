use superadmin::requestactions::{Write, accepted_day, midnight, validate_create, validate_update};

#[test]
fn requires_a_padded_ascii_day_at_utc_midnight() {
    assert_eq!(
        midnight("0000-02-29").as_deref(),
        Some("0000-02-29T00:00:00.000Z")
    );
    for invalid in [
        "2024-2-29",
        "2024/02/29",
        "2024-02-29 ",
        "２０２４-02-29",
        "202x-02-29",
    ] {
        assert_eq!(midnight(invalid), None);
    }
}

#[test]
fn rollover_does_not_read_the_clock() {
    let valid = accepted_day::<()>("2025-02-29", "2025-03-01T00:00:00.000Z", 1.0, || {
        panic!("unexpected clock read")
    });
    assert_eq!(valid, Ok(false));
}

#[test]
fn next_utc_midnight_is_inclusive() {
    let valid =
        |time, cutoff| accepted_day("2024-02-29", "2024-02-29T00:00:00.000Z", time, || cutoff);
    assert_eq!(valid(10.0, Ok(10.0)), Ok(true));
    assert_eq!(valid(11.0, Ok(10.0)), Ok(false));
    assert_eq!(valid(9.0, Ok(10.0)), Ok(true));
    assert_eq!(valid(9.0, Err("clock")), Err("clock"));
}

#[test]
fn creation_prioritizes_email_then_type_then_date() {
    let types = ["access", "erasure", "rectification", "objection"].map(str::to_owned);
    let check = |email, kind, date| validate_create(email, kind, &types, date);
    assert_eq!(
        check(false, None, None),
        Err("A valid subject email is required".into())
    );
    assert_eq!(
        check(true, Some("Access"), None),
        Err("type must be one of: access, erasure, rectification, objection".into())
    );
    assert_eq!(
        check(true, Some("access"), None),
        Err("Enter the date the request was received".into())
    );
    for kind in &types {
        assert_eq!(check(true, Some(kind), Some(42)), Ok(42));
    }
}

#[test]
fn update_requires_both_statuses_after_id() {
    let statuses = ["received", "in_progress", "fulfilled", "rejected"].map(str::to_owned);
    let check = |id, status, expected| validate_update(id, status, expected, &statuses);
    assert_eq!(check(false, None, None), Err("A request id is required"));
    for status in &statuses {
        assert_eq!(check(true, Some(status), None), Err("Unknown status"));
        assert_eq!(
            check(true, Some("archived"), Some(status)),
            Err("Unknown status")
        );
        for expected in &statuses {
            assert_eq!(check(true, Some(status), Some(expected)), Ok(()));
        }
    }
}

#[test]
fn only_successful_writes_produce_audit_actions() {
    assert_eq!(Write::Created.audit_action(), Ok("privacy.request_create"));
    assert_eq!(Write::Updated.audit_action(), Ok("privacy.request_update"));
    assert_eq!(
        Write::Stale.audit_action(),
        Err(
            "Someone else already updated this request. Its current status is shown below - review it and try again."
        )
    );
}
