use superadmin::inbox::{FIELDS, Source, TAKE, counts, fallback, page_end, status_index};

#[test]
fn lookahead_is_excluded_only_after_a_full_page() {
    assert_eq!(TAKE, 26);
    for size in [0, 1, 24, 25] {
        assert_eq!(page_end(size), None);
    }
    for size in [26, 50] {
        assert_eq!(page_end(size), Some(25));
    }
}

#[test]
fn only_an_empty_page_with_a_resolved_cursor_restarts() {
    assert!(fallback(0, true));
    assert!(!fallback(0, false));
    assert!(!fallback(1, true));
    assert!(!fallback(1, false));
}

#[test]
fn view_preserves_field_order_and_origin() {
    use Source::{Lead, Request, Status};
    assert_eq!(
        FIELDS,
        [
            ("id", Request),
            ("email", Lead),
            ("name", Lead),
            ("company", Lead),
            ("phone", Lead),
            ("subject", Request),
            ("message", Request),
            ("sourceUrl", Request),
            ("status", Status),
            ("newsletterConsent", Lead),
            ("consentAt", Lead),
            ("createdAt", Request),
        ]
    );
}

#[test]
fn status_matching_uses_the_supplied_spelling_and_order() {
    let names = ["first", "in_progress", "last"];
    assert_eq!(status_index(&names, &"in_progress"), Some(1));
    assert_eq!(status_index(&names, &"last"), Some(2));
    assert_eq!(status_index(&names, &"IN_PROGRESS"), None);
    assert_eq!(status_index(&names, &"in progress"), None);
}

#[test]
fn grouped_counts_start_at_zero_and_last_value_wins() {
    assert_eq!(counts(3, 0, []), [0, 0, 0]);
    assert_eq!(counts(4, 0, [(3, 2), (0, 6), (3, 5)]), [6, 0, 0, 5]);
}
