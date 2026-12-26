use superadmin::userpages::{Account, detail, directory, row};

#[test]
fn links_drop_only_the_fields_that_change() {
    let all = directory(false, false, false);
    assert!(!all.search && !all.keep_type);
    assert!(all.current.is_empty());
    assert_eq!(all.clear, None);
    assert_eq!(all.first, None);
    assert_eq!(all.next, ["cursor"]);
    let filtered = directory(true, true, true);
    assert!(filtered.search && filtered.keep_type);
    assert_eq!(filtered.current, ["search", "cursor", "type"]);
    assert_eq!(filtered.first.unwrap(), ["search", "type"]);
    assert_eq!(filtered.clear.unwrap(), ["type"]);
    assert_eq!(filtered.next, filtered.current);
    let tab = directory(true, false, false);
    assert_eq!(tab.current, ["search"]);
    assert!(tab.clear.unwrap().is_empty());
}

#[test]
fn row_clips_after_fourteen_units_and_uses_join_date_without_signin() {
    let fallback = row(14.0, false);
    assert_eq!(fallback.truncate_at, None);
    assert!(fallback.joined);
    assert_eq!(
        fallback.title,
        "Has not signed in since lastSignInAt tracking was enabled — falling back to account creation time"
    );
    let seen = row(15.0, true);
    assert_eq!(seen.truncate_at, Some(14));
    assert!(!seen.joined);
    assert_eq!(seen.title, "Last sign-in");
}

fn account() -> Account {
    Account {
        bootstrap: false,
        own: false,
        admin: false,
        verified_devices: 0,
        email_methods: 0,
        all_verified: true,
    }
}

#[test]
fn bootstrap_precedes_self_and_both_hide_management() {
    for admin in [false, true] {
        for own in [false, true] {
            let protected = detail(Account {
                bootstrap: true,
                own,
                admin,
                ..account()
            });
            assert_eq!(protected.access, "bootstrap");
            assert_eq!(
                protected.role_hint,
                "Granted via the environment bootstrap allowlist and cannot be changed from here."
            );
            assert!(!protected.can_manage);
            let other = detail(Account {
                own,
                admin,
                ..account()
            });
            assert_eq!(other.access, if admin { "role" } else { "none" });
            assert_eq!(other.can_manage, !own);
            assert_eq!(
                other.role_hint,
                match (own, admin) {
                    (true, _) => "You cannot change your own access.",
                    (false, true) => "Can manage every user and organization in this panel.",
                    (false, false) => "Standard account with no super-admin access.",
                }
            );
        }
    }
}

#[test]
fn verification_distinguishes_missing_and_unverified_methods() {
    for (verified_devices, label) in [
        (0, "No verified TOTP device"),
        (1, "TOTP active (1 device)"),
        (3, "TOTP active (3 devices)"),
    ] {
        for (email_methods, all_verified, expected) in [
            (0, true, None),
            (1, true, Some(true)),
            (2, false, Some(false)),
        ] {
            let view = detail(Account {
                verified_devices,
                email_methods,
                all_verified,
                ..account()
            });
            assert_eq!(view.email_verified, expected);
            assert_eq!(view.has_device, verified_devices != 0);
            assert_eq!(view.totp_status_label, label);
        }
    }
}
