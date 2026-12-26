use superadmin::audit::{Filter, database_filter, page, search_literal};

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
