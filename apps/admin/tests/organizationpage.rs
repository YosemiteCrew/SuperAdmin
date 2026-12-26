use superadmin::organizationpage::{navigation, view};

#[test]
fn default_navigation_omits_optional_fields() {
    let keys = ["production".into(), "development".into()];
    let nav = navigation("unknown", "", "true", "unknown", &keys, "production");
    assert_eq!(nav.active_filter, "all");
    assert_eq!(nav.environment, "production");
    assert!(!nav.demo && !nav.keep_status && !nav.keep_environment);
    assert_eq!(nav.row_suffix, "");
    assert_eq!(nav.environments["production"], "");
    assert_eq!(nav.environments["development"], "?env=development");
    assert!(nav.tabs[0].active);
    assert_eq!(nav.tabs[1].suffix, "?status=pending");
}

#[test]
fn links_preserve_form_encoding_and_field_order() {
    let keys = ["production".into(), "development".into()];
    let nav = navigation(
        "verified",
        "* ~+&=🦉",
        "1",
        "development",
        &keys,
        "production",
    );
    assert!(nav.demo && nav.keep_status && nav.keep_environment);
    assert_eq!(
        nav.tabs
            .iter()
            .map(|t| (t.label, t.active))
            .collect::<Vec<_>>(),
        [
            ("All", false),
            ("Pending", false),
            ("Verified", true),
            ("Suspended", false)
        ]
    );
    assert_eq!(nav.row_suffix, "?demo=1&env=development");
    assert_eq!(
        nav.tabs[0].suffix,
        "?search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1&env=development"
    );
    assert_eq!(
        nav.tabs[2].suffix,
        "?status=verified&search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1&env=development"
    );
    assert_eq!(
        nav.environments["production"],
        "?status=verified&search=*+%7E%2B%26%3D%F0%9F%A6%89&demo=1"
    );
}

#[test]
fn errors_and_empty_lists_hide_counts_and_banner() {
    for (failed, total) in [(true, 2.0), (true, 0.0), (false, 0.0)] {
        let page = view(failed, total, 2.0, 0.0);
        assert_eq!(page.failed, failed);
        assert_eq!(page.empty_message, "No organizations yet.");
        assert!(page.count_label.is_none() && page.banner.is_none() && page.no_match.is_none());
    }
}

#[test]
fn pending_banner_counts_all_businesses_even_without_hits() {
    let one = view(false, 1.0, 1.0, 0.0);
    assert_eq!(one.count_label, Some("business"));
    assert_eq!(one.banner, Some("business is"));
    assert_eq!(one.no_match, Some("No organizations match these filters."));
    let many = view(false, 3.0, 2.0, 1.0);
    assert_eq!(many.count_label, Some("businesses"));
    assert_eq!(many.banner, Some("businesses are"));
    assert!(many.no_match.is_none());
    assert!(view(false, 1.0, 0.0, 1.0).banner.is_none());
}
