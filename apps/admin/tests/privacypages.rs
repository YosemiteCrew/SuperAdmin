use superadmin::privacypages::{STATS, can_erase, consent, empty_section, newsletter, tone};

#[test]
fn stat_order_and_tones_distinguish_positive_overdue_counts() {
    assert_eq!(
        STATS,
        [("total", "Total"), ("open", "Open"), ("overdue", "Overdue")]
    );
    assert_eq!(tone("total", 2.0), None);
    assert_eq!(tone("open", 2.0), Some("blue"));
    for n in [-1.0, 0.0, f64::NAN] {
        assert_eq!(tone("overdue", n), Some("neutral"));
    }
    assert_eq!(tone("overdue", 1.0), Some("danger"));
}

#[test]
fn only_the_exact_request_type_offers_erasure() {
    for kind in [
        None,
        Some("access"),
        Some("erasure "),
        Some("Erasure"),
        Some("objection"),
        Some("rectification"),
    ] {
        assert!(!can_erase(kind));
    }
    assert!(can_erase(Some("erasure")));
}

#[test]
fn empty_history_keeps_the_list_while_empty_consent_has_a_message() {
    assert_eq!(
        empty_section("lead", true, None),
        Some("this address is not a marketing lead")
    );
    assert_eq!(empty_section("lead", false, None), None);
    assert_eq!(
        empty_section("consent", false, Some(0.0)),
        Some("no consent decisions are linked to this address")
    );
    assert_eq!(empty_section("consent", false, Some(1.0)), None);
    assert_eq!(empty_section("dataRequests", false, Some(0.0)), None);
}

#[test]
fn newsletter_labels_distinguish_opt_in() {
    assert_eq!(newsletter(true), "Subscribed");
    assert_eq!(newsletter(false), "Not subscribed");
}

#[test]
fn consent_labels_keep_their_corresponding_colors() {
    assert_eq!(
        consent(true),
        ("granted", "text-[color:var(--avatar-green-ink)]")
    );
    assert_eq!(
        consent(false),
        ("withdrawn", "text-[color:var(--danger-text)]")
    );
}
