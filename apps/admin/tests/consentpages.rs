use superadmin::consentpages::{
    CATEGORIES, decision, empty, initials, next_prefix, no_events, search_bounds, suffix,
    truncate_at,
};

#[test]
fn search_uses_js_whitespace_and_keeps_unpaired_units() {
    assert_eq!(
        search_bounds(&[0xfeff, 0x20, 0xd800, 0x85, 0xdc00, 0x2028]),
        (2, 5)
    );
    assert_eq!(search_bounds(&[0x85]), (0, 1));
    assert_eq!(search_bounds(&[0x20, 0x09]), (0, 0));
    assert_eq!(search_bounds(&[]), (0, 0));
}

#[test]
fn pagination_includes_only_nonempty_search() {
    assert_eq!(next_prefix(""), "/consent?cursor=");
    assert_eq!(next_prefix("a%2Fb"), "/consent?search=a%2Fb&cursor=");
}

#[test]
fn empty_register_distinguishes_no_match() {
    assert!(empty(1.0, true).is_none());
    let blank = empty(0.0, false).unwrap();
    assert_eq!(
        (blank.before, blank.after),
        ("No consent recorded yet.", "")
    );
    let filtered = empty(0.0, true).unwrap();
    assert_eq!(
        (filtered.before, filtered.after),
        ("No consent records matched “", "”.")
    );
}

#[test]
fn truncation_is_strict_at_each_limit() {
    for (compact, length) in [(true, 12), (false, 20)] {
        assert_eq!(truncate_at(length as f64, compact), None);
        assert_eq!(truncate_at((length + 1) as f64, compact), Some(length));
    }
}

#[test]
fn initials_use_first_two_words_or_unmodified_prefix() {
    assert!(initials("").is_empty());
    assert_eq!(initials("x"), [0]);
    assert_eq!(initials("..x"), [0, 1]);
    assert_eq!(initials("_xx._-x.x"), [1, 6]);
    assert_eq!(initials("xx-x"), [0, 3]);
}

#[test]
fn only_one_event_is_singular() {
    assert_eq!(suffix(0.0), "s");
    assert_eq!(suffix(1.0), "");
    assert_eq!(suffix(2.0), "s");
}

#[test]
fn empty_trail_requires_zero_events() {
    assert!(no_events(0.0));
    assert!(!no_events(1.0));
}

#[test]
fn event_decisions_have_no_unset_state() {
    assert_eq!(CATEGORIES, ["analytics", "marketing"]);
    assert_eq!(decision(true), "granted");
    assert_eq!(decision(false), "withdrawn");
}
