use superadmin::access::{account_state, disable_change, invite_allowed};

#[test]
fn retry_is_reserved_for_the_initial_signin_read() {
    for scope in ["signin", "page", "mutation"] {
        for retried in [false, true] {
            assert_eq!(account_state(scope, Some(true), retried), "blocked");
            assert_eq!(account_state(scope, Some(false), retried), "active");
        }
    }
    assert_eq!(account_state("signin", None, false), "retry");
    assert_eq!(account_state("signin", None, true), "blocked");
    for retry in [false, true] {
        assert_eq!(account_state("mutation", None, retry), "blocked");
        assert_eq!(account_state("page", None, retry), "active");
        assert_eq!(account_state("other", Some(false), retry), "blocked");
    }
}

#[test]
fn manual_changes_preserve_an_existing_date() {
    assert_eq!(disable_change(false, false), "disable");
    assert_eq!(disable_change(false, true), "disable");
    assert_eq!(disable_change(true, false), "unchanged");
    assert_eq!(disable_change(true, true), "manual");
}

#[test]
fn invitations_need_the_local_destination_and_a_value() {
    let origin = "https://internal.invalid";
    assert!(invite_allowed(origin, "/accept-invite", true));
    assert!(!invite_allowed(origin, "/accept-invite", false));
    assert!(!invite_allowed(origin, "/accept-invite/", true));
    assert!(!invite_allowed(
        "https://example.test",
        "/accept-invite",
        true
    ));
}
