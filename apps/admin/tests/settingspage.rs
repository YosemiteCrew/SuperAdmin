use superadmin::settingspage::*;

#[test]
fn session_selection_keeps_source_order_and_skips_missing_entries() {
    assert!(session_indices(&[]).is_empty());
    assert!(session_indices(&[false, false]).is_empty());
    assert_eq!(
        session_indices(&[false, true, true, false, true]),
        [1, 2, 4]
    );
}

#[test]
fn device_status_distinguishes_failure_from_an_empty_result() {
    assert_eq!(device_label(None), "Status unavailable");
    assert_eq!(device_label(Some(0)), "No verified device");
    assert_eq!(device_label(Some(1)), "1 verified device");
    assert_eq!(device_label(Some(12)), "12 verified devices");
}

#[test]
fn admin_verb_agrees_only_with_exactly_one() {
    assert_eq!(admin_label(1.0), "account holds");
    for count in [0.0, 1.5, 2.0, f64::NAN] {
        assert_eq!(admin_label(count), "accounts hold");
    }
}

#[test]
fn bootstrap_fallback_is_hidden_for_a_populated_list() {
    assert_eq!(
        bootstrap_placeholder(0.0),
        Some("None configured (set SUPERADMIN_BOOTSTRAP_EMAILS).")
    );
    assert_eq!(bootstrap_placeholder(1.0), None);
    assert_eq!(bootstrap_placeholder(2.0), None);
}

fn fixture() -> Item<&'static str> {
    page(Settings {
        email: "address",
        profile: "name form",
        change_email: "new address",
        theme: "switch",
        device: "two devices",
        sessions: "list",
        system: vec![("Environment", "dev"), ("Build", "sample")],
        count: "count",
        label: "phrase",
        bootstrap: "initial",
        timeline: "events",
    })
}

type Part = Item<&'static str>;
fn children(node: &Part) -> &[Part] {
    match node {
        Item::Element { children, .. } => children,
        _ => panic!("expected a container"),
    }
}
fn values(node: &Part) -> Vec<&'static str> {
    match node {
        Item::Text(s) | Item::Value(s) => vec![*s],
        Item::Element { children, .. } => children.iter().flat_map(values).collect(),
    }
}
fn attribute<'a>(node: &'a Part, tag: &str, attr: &str) -> &'a str {
    let Item::Element {
        tag: name, props, ..
    } = node
    else {
        panic!("expected {tag}")
    };
    assert_eq!(*name, tag);
    props.iter().find(|(k, _)| *k == attr).unwrap().1
}

#[test]
fn profile_and_theme_keep_their_own_sections() {
    let root = fixture();
    assert_eq!(
        values(&children(&root)[0]),
        ["Settings", "Manage your profile, security, and the panel."]
    );
    let personal = children(&children(&children(&root)[1])[0]);
    assert_eq!(personal.len(), 4);
    let account = &personal[0];
    assert_eq!(
        attribute(account, "section", "aria-labelledby"),
        "profile-heading"
    );
    assert_eq!(
        attribute(&children(account)[0], "h2", "id"),
        "profile-heading"
    );
    assert_eq!(
        values(account),
        [
            "Profile",
            "Signed in as",
            " ",
            "address",
            "name form",
            "Sign-in email",
            "Change the email you sign in with. The new address must be verified.",
            "new address"
        ]
    );
    assert_eq!(
        attribute(&personal[1], "section", "aria-labelledby"),
        "appearance-heading"
    );
    assert_eq!(
        values(&personal[1]),
        [
            "Appearance",
            "Match the system setting, or force light or dark.",
            "switch"
        ]
    );
    let arrangement = &children(&personal[1])[0];
    assert!(
        attribute(arrangement, "div", "className")
            .split_whitespace()
            .any(|name| name == "flex-wrap")
    );
    assert!(
        attribute(&children(arrangement)[0], "div", "className")
            .split_whitespace()
            .any(|name| name == "flex-1")
    );
    assert!(
        attribute(&children(arrangement)[0], "div", "className")
            .split_whitespace()
            .any(|name| name == "max-w-max")
    );
    assert_eq!(values(&personal[3]), ["list"]);
}

#[test]
fn the_two_device_controls_have_distinct_destinations() {
    let root = fixture();
    let personal = children(&children(&children(&root)[1])[0]);
    let security = &personal[2];
    let entries = children(&children(security)[1]);
    let manage = &children(&entries[0])[1];
    assert_eq!(attribute(manage, "Link", "href"), "/auth/mfa/totp");
    assert_eq!(
        values(&entries[0]),
        [
            "Two-factor authentication",
            "two devices",
            " · TOTP is required for all super admins.",
            "Manage device"
        ]
    );
    let form = &children(&entries[1])[1];
    assert!(matches!(form, Item::Element { tag: "form", .. }));
    let button = &children(form)[0];
    assert_eq!(attribute(button, "button", "type"), "submit");
    assert_eq!(values(button), ["Sign out everywhere"]);
}

#[test]
fn system_keys_and_values_follow_the_original_row_order() {
    let root = fixture();
    let panel = children(&children(&children(&root)[1])[1]);
    let system = &panel[0];
    assert_eq!(
        attribute(system, "section", "aria-labelledby"),
        "system-heading"
    );
    assert_eq!(
        values(system),
        ["System", "Environment", "dev", "Build", "sample"]
    );
    let entries = children(&children(system)[1]);
    assert_eq!(entries.len(), 2);
    for (entry, expected) in entries.iter().zip(["Environment", "Build"]) {
        let Item::Element { key, .. } = entry else {
            panic!("expected a system row")
        };
        assert_eq!(*key, Some(expected));
    }
}

#[test]
fn access_and_recent_activity_keep_their_labels_and_destinations() {
    let root = fixture();
    let panel = children(&children(&children(&root)[1])[1]);
    assert_eq!(panel.len(), 3);
    let rows = children(&children(&panel[1])[1]);
    assert_eq!(attribute(&children(&rows[0])[1], "Link", "href"), "/users");
    assert_eq!(
        values(&panel[1]),
        [
            "Access",
            "Super admins",
            "count",
            " ",
            "phrase",
            " ",
            "the superadmin role.",
            "Manage",
            "Bootstrap allowlist",
            "initial"
        ]
    );
    let recent = children(&panel[2]);
    assert_eq!(
        attribute(&children(&recent[0])[1], "Link", "href"),
        "/audit"
    );
    assert_eq!(
        values(&panel[2]),
        ["Your recent activity", "View all →", "events"]
    );
}
