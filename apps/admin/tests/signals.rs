use superadmin::signals::{detect, valid_contact_id, valid_request_type};

#[test]
fn separates_fields_and_keeps_each_matching_phrase_once() {
    assert!(detect("Please delete", "my account").is_empty());
    assert!(detect("Sales", "Can I import all clinic data?").is_empty());
    let signals = detect("DELETE\nmy account", "Delete my account. Forget me. DSAR.");
    assert_eq!(signals.len(), 2);
    assert_eq!(signals[0].kind, "erasure");
    assert_eq!(signals[0].phrases, ["delete my account", "forget me"]);
    assert_eq!(signals[1].kind, "access");
    assert_eq!(signals[1].phrases, ["dsar"]);
}

#[test]
fn preserves_category_order_ascii_boundaries_and_whitespace() {
    let signals = detect(
        "Don’t email me",
        "éDSAR! Fix\u{feff} my data. Erase my account.",
    );
    let names: Vec<_> = signals.iter().map(|s| s.kind).collect();
    assert_eq!(names, ["access", "erasure", "rectification", "objection"]);
    assert_eq!(signals[2].phrases, ["fix my data"]);
    assert_eq!(signals[3].phrases, ["don't email me"]);
    assert!(detect("", "_dsar fooDSAR").is_empty());
}

#[test]
fn bounds_text_in_utf16_units_before_normalization() {
    let prefix = "🐾".repeat(2996);
    assert_eq!(detect("", &format!("{prefix} DSAR")).len(), 1);
    assert!(detect("", &format!("{prefix}  DSAR")).is_empty());
}

#[test]
fn accepts_only_plain_contact_ids_and_known_request_types() {
    for id in ["0", "aZ_38-x", &"a".repeat(64)] {
        assert!(valid_contact_id(id));
    }
    for id in ["", " ", "a?", "æ", "a.b", &"a".repeat(65)] {
        assert!(!valid_contact_id(id));
    }
    for kind in ["access", "erasure", "rectification", "objection"] {
        assert!(valid_request_type(kind));
    }
    assert!(!valid_request_type("Access"));
    assert!(!valid_request_type(""));
}
