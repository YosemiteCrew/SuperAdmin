use superadmin::useractions::{Action, Effect::*, Outcome::*, Plan, Plan::Complete};

const DETAIL: superadmin::useractions::Effect = Detail { prefix: "/users/" };

fn audit(action: &'static str) -> superadmin::useractions::Effect {
    Audit { action }
}

#[test]
fn targets_distinguish_missing_empty_and_self() {
    use Action::*;
    for action in [
        Disable,
        Enable,
        Verify,
        Unverify,
        RevokeSession,
        RevokeAll,
        ResetMfa,
        Grant,
        Revoke,
        Export,
    ] {
        assert!(!action.accepts(None, false));
        assert_eq!(action.accepts(Some(0), false), matches!(action, RevokeAll));
        assert!(action.accepts(Some(1), false));
        assert_eq!(action.accepts(Some(1), true), !matches!(action, Disable));
    }
}

#[test]
fn disable_checks_protection_and_retries_revocation() {
    assert_eq!(Bootstrap { protected: true }.plan(), Plan::Stop);
    assert_eq!(Bootstrap { protected: false }.plan(), Plan::Disable);
    assert_eq!(
        Disabled { changed: false }.plan(),
        Complete {
            effects: vec![RevokeAll, DETAIL]
        }
    );
    assert_eq!(
        Disabled { changed: true }.plan(),
        Complete {
            effects: vec![audit("user.disable"), RevokeAll, DETAIL]
        }
    );
}

#[test]
fn enable_requires_numeric_metadata() {
    assert_eq!(
        Metadata { numeric: false }.plan(),
        Complete {
            effects: vec![DETAIL]
        }
    );
    assert_eq!(
        Metadata { numeric: true }.plan(),
        Complete {
            effects: vec![Enable, audit("user.enable"), DETAIL]
        }
    );
}

#[test]
fn email_audits_only_changes() {
    for (verified, event) in [(true, "user.email_verify"), (false, "user.email_unverify")] {
        assert_eq!(
            Email {
                verified,
                changed: false
            }
            .plan(),
            Complete {
                effects: vec![DETAIL]
            }
        );
        assert_eq!(
            Email {
                verified,
                changed: true
            }
            .plan(),
            Complete {
                effects: vec![audit(event), DETAIL]
            }
        );
    }
}

#[test]
fn session_requires_owner_and_success() {
    assert_eq!(Session { found: false }.plan(), Plan::Stop);
    assert_eq!(Session { found: true }.plan(), Plan::RevokeSession);
    assert_eq!(Revoked { revoked: false }.plan(), Plan::Stop);
    assert_eq!(
        Revoked { revoked: true }.plan(),
        Complete {
            effects: vec![
                audit("user.session_revoke"),
                DETAIL,
                Refresh { path: "/settings" }
            ]
        }
    );
    assert_eq!(
        Sessions { count: 0 }.plan(),
        Complete {
            effects: vec![DETAIL]
        }
    );
    assert_eq!(
        Sessions { count: 1 }.plan(),
        Complete {
            effects: vec![audit("user.session_revoke_all"), DETAIL]
        }
    );
}

#[test]
fn mfa_audits_either_effect_once() {
    assert_eq!(
        Mfa {
            removed: false,
            sessions: false
        }
        .plan(),
        Complete {
            effects: vec![DETAIL]
        }
    );
    for (removed, sessions) in [(true, false), (false, true), (true, true)] {
        assert_eq!(
            Mfa { removed, sessions }.plan(),
            Complete {
                effects: vec![audit("user.mfa_reset"), DETAIL]
            }
        );
    }
}

#[test]
fn role_requires_permission_and_actual_change() {
    assert_eq!(Permission { allowed: false }.plan(), Plan::Stop);
    assert_eq!(Permission { allowed: true }.plan(), Plan::RemoveRole);
    for outcome in [
        Granted {
            ok: false,
            already_held: false,
        },
        Granted {
            ok: false,
            already_held: true,
        },
        Granted {
            ok: true,
            already_held: true,
        },
        Removed {
            ok: false,
            held: true,
        },
        Removed {
            ok: false,
            held: false,
        },
        Removed {
            ok: true,
            held: false,
        },
    ] {
        assert_eq!(
            outcome.plan(),
            Complete {
                effects: vec![DETAIL]
            }
        );
    }
    assert_eq!(
        Granted {
            ok: true,
            already_held: false
        }
        .plan(),
        Complete {
            effects: vec![audit("role.grant"), DETAIL]
        }
    );
    assert_eq!(
        Removed {
            ok: true,
            held: true
        }
        .plan(),
        Complete {
            effects: vec![audit("role.revoke"), DETAIL]
        }
    );
}

#[test]
fn list_role_removal_refreshes_both_views_after_any_event() {
    let list = || Refresh { path: "/admins" };
    for (ok, held) in [(false, true), (true, false), (false, false)] {
        assert_eq!(
            AdminRemoved { ok, held }.plan(),
            Complete {
                effects: vec![list(), DETAIL]
            }
        );
    }
    assert_eq!(
        AdminRemoved {
            ok: true,
            held: true
        }
        .plan(),
        Complete {
            effects: vec![audit("role.revoke"), list(), DETAIL]
        }
    );
}

#[test]
fn download_follows_audit_only_for_present_bundle() {
    assert_eq!(Bundle { found: false }.plan(), Plan::Stop);
    assert_eq!(
        Bundle { found: true }.plan(),
        Complete {
            effects: vec![audit("user.data_export"), Download { indent: 2 }]
        }
    );
}
