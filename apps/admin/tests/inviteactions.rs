use superadmin::inviteactions::{
    Access, access, audit, grant_error, looks_like_email, status_error,
};

#[test]
fn syntax_uses_first_at_and_last_domain_dot() {
    for value in ["", "@a.b", "a@b", "a@.b", "a@b.", "a@x.y.", "a.b"] {
        assert!(!looks_like_email(&value.encode_utf16().collect::<Vec<_>>()));
    }
    for value in ["x@y.z", "x@@y.z", "中@.x.y", "🦀@β.γ", "a b@x.y"] {
        assert!(looks_like_email(&value.encode_utf16().collect::<Vec<_>>()));
    }
    assert!(looks_like_email(&[0xd800, 64, 0xdc00, 46, 0xd800]));
}

#[test]
fn only_initial_pending_can_continue() {
    assert_eq!(status_error(Some("pending"), false), None);
    assert_eq!(
        status_error(Some("pending"), true),
        Some("The invite status changed. Try again.")
    );
    for conflict in [true, false] {
        for (status, message) in [
            (None, "Invite not found or already used."),
            (Some("used"), "This invite has already been used."),
            (
                Some("expired"),
                "This invite link has expired. Ask a super-admin to generate a new one.",
            ),
            (Some("revoked"), "This invite has been revoked."),
            (Some("PENDING"), "Invite not found or already used."),
        ] {
            assert_eq!(status_error(status, conflict), Some(message));
        }
    }
}

#[test]
fn account_denial_precedes_device_state() {
    for complete in [true, false] {
        for enrolled in [None, Some(true), Some(false)] {
            assert_eq!(
                access(true, complete, enrolled),
                Access::Denied("This account cannot accept invitations. Contact a super-admin.")
            );
        }
    }
}

#[test]
fn incomplete_sessions_need_a_device_check() {
    assert_eq!(access(false, true, None), Access::Claim);
    assert_eq!(access(false, false, None), Access::CheckDevices);
    assert_eq!(access(false, false, Some(false)), Access::Claim);
    assert_eq!(
        access(false, false, Some(true)),
        Access::Denied("Complete your second factor before accepting this invitation.")
    );
}

#[test]
fn only_exact_grant_success_completes() {
    assert_eq!(grant_error("OK"), None);
    for status in ["", "ok", "OK ", "UNKNOWN_ROLE_ERROR"] {
        assert_eq!(
            grant_error(status),
            Some("The super-admin role is unavailable.")
        );
    }
}

#[test]
fn audit_destinations_follow_the_action() {
    assert_eq!(audit("create"), Some(("invite.create", "/invites")));
    assert_eq!(audit("revoke"), Some(("invite.revoke", "/invites")));
    assert_eq!(audit("use"), Some(("invite.use", "/dashboard")));
    assert_eq!(audit("other"), None);
}
