use superadmin::invitepages::{Status, presentation};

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
