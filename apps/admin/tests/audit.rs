use superadmin::audit::{
    Filter, database_filter, day_bound, href, page, requested_page, search_literal,
};

#[test]
fn history_dates_keep_invalid_filters_open_and_include_the_last_millisecond() {
    for end in [true, false] {
        assert_eq!(day_bound(f64::NAN, end), None);
    }
    assert_eq!(day_bound(-86_400_000.0, false), Some(-86_400_000.0));
    assert_eq!(day_bound(-86_400_000.0, true), Some(-1.0));
    assert_eq!(day_bound(0.0, true), Some(86_399_999.0));
}

#[test]
fn history_pages_require_positive_integers_before_clamping() {
    for bad in [
        0.0,
        -2.0,
        0.5,
        1.25,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert_eq!(requested_page(bad), 1.0);
    }
    for page in [1.0, 2.0, 17.0, 1e21] {
        assert_eq!(requested_page(page), page);
    }
}

#[test]
fn history_links_keep_filters_in_form_order_and_omit_defaults() {
    assert_eq!(href("all", "", "", "", 1.0, "1"), "/audit");
    assert_eq!(href("all", "", "", "", 2.0, "2"), "/audit?page=2");
    assert_eq!(
        href("all", "", "", "1970-01-02", 1.0, "1"),
        "/audit?to=1970-01-02"
    );
    assert_eq!(
        href("role.grant", "a & b", "1970-01-02", "1970-02-01", 3.0, "3"),
        "/audit?action=role.grant&q=a+%26+b&from=1970-01-02&to=1970-02-01&page=3"
    );
}

#[test]
fn history_links_encode_the_query_as_form_bytes() {
    assert_eq!(
        href("all", "AZaz09*-._ ~+%?#=:/\nÅ🦀", "", "", 1e21, "1e+21"),
        "/audit?q=AZaz09*-._+%7E%2B%25%3F%23%3D%3A%2F%0A%C3%85%F0%9F%A6%80&page=1e%2B21"
    );
}

#[test]
fn omits_inactive_database_filters_and_keeps_each_bound_independent() {
    for action in [None, Some(String::new()), Some("all".into())] {
        let filter = database_filter(action, " \t\u{feff}", None, None);
        assert!(filter.action.is_none());
        assert!(filter.bounds.is_empty());
        assert!(filter.alternatives.is_none());
    }
    let start = database_filter(None, "", Some(0.0), None);
    assert_eq!(start.bounds, [("gte", 0.0)]);
    let end = database_filter(None, "", None, Some(-1.0));
    assert_eq!(end.bounds, [("lte", -1.0)]);
}

#[test]
fn combines_case_preserving_literal_alternatives_with_action_and_inclusive_dates() {
    let filter = database_filter(Some("org.verify".into()), r" Å_b%\c ", Some(0.0), Some(7.0));
    assert_eq!(filter.action.as_deref(), Some("org.verify"));
    assert_eq!(filter.bounds, [("gte", 0.0), ("lte", 7.0)]);
    let literal = serde_json::json!({ "contains": r"Å\_b\%\\c", "mode": "insensitive" });
    assert_eq!(
        filter.alternatives,
        Some(serde_json::json!([
            { "actorEmail": literal },
            { "targetLabel": literal },
            { "targetId": literal }
        ]))
    );
}

#[test]
fn matches_action_and_both_endpoints_of_the_time_window() {
    let filter = Filter::new(Some("org.verify".into()), "", Some(10.0), Some(20.0));
    assert!(filter.includes("org.verify", 10.0));
    assert!(filter.includes("org.verify", 20.0));
    assert!(!filter.includes("org.verify", 9.0));
    assert!(!filter.includes("org.verify", 21.0));
    assert!(!filter.includes("org.suspend", 15.0));
    for action in [None, Some("all".into())] {
        let all = Filter::new(action, " \t ", None, None);
        assert!(all.includes("org.suspend", 0.0));
        assert!(all.search.is_empty());
    }
}

#[test]
fn searches_actor_label_and_id_as_one_case_insensitive_string() {
    let matches = |term| {
        Filter::new(None, term, None, None).matches_text("Staff@example.test", "Åland", "ORG-72")
    };
    assert!(matches("\u{feff}STAFF "));
    assert!(matches("test åland org-7"));
    assert!(matches("72"));
    assert!(!matches("org-73"));
    assert!(Filter::new(None, "test  o", None, None).matches_text(
        "staff@example.test",
        "",
        "org-72"
    ));
}

#[test]
fn looks_up_wildcards_and_backslashes_literally() {
    assert_eq!(search_literal(" \t\u{feff}50%\\_ \n"), r"50\%\\\_");
    assert_eq!(search_literal("\u{85}Åland"), "\u{85}Åland");
}

#[test]
fn shares_page_offsets_between_full_and_partial_results() {
    for (total, requested, number, pages, start, end) in [
        (0.0, 3.0, 1.0, 1.0, 0.0, 25.0),
        (50.0, -1.0, 1.0, 2.0, 0.0, 25.0),
        (75.0, 2.0, 2.0, 3.0, 25.0, 50.0),
        (51.0, 9.0, 3.0, 3.0, 50.0, 75.0),
    ] {
        let p = page(total, requested, 25.0);
        assert_eq!(
            (p.number, p.pages, p.start, p.end),
            (number, pages, start, end)
        );
    }
    let empty = page(0.0, 2.0, 0.0);
    assert!(
        empty.pages.is_nan() && empty.number.is_nan() && empty.start.is_nan() && empty.end.is_nan()
    );
}
