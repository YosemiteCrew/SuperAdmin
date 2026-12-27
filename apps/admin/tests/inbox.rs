#[path = "support/query.rs"]
mod query;
use query::materialize;
use serde_json::json;
use superadmin::inbox::{
    self, Boundary, FIELDS, Source, TAKE, counts, fallback, page_end, status_index,
};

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

#[test]
fn unfiltered_requests_exclude_spam_and_need_no_bookmark() {
    assert_eq!(
        materialize(inbox::plan(None, None)),
        json!({"filter":{"status":{"not":"spam"}}, "bookmark":null})
    );
}

#[test]
fn bookmark_stays_independent_of_the_selected_status() {
    for status in ["spam", "new", "in_progress", "closed"] {
        let plan = inbox::plan(Some(json!(status)), Some(json!("r+Ω")));
        assert_eq!(
            materialize(plan),
            json!({"filter":{"status":status}, "bookmark":{"where":{"id":"r+Ω"}, "select":{"createdAt":true}}})
        );
    }
}

#[test]
fn unresolved_bookmark_reads_the_first_window_with_one_extra_row() {
    let filter = json!({"status":{"not":"spam"}});
    assert_eq!(
        materialize(inbox::page_query(filter.clone(), None)),
        json!({
            "where":{"AND":[filter,{}]},
            "include":{"lead":true},
            "orderBy":[{"createdAt":"desc"},{"id":"desc"}],
            "take":26
        })
    );
}

#[test]
fn equal_instants_use_the_id_as_a_strict_tie_breaker() {
    let filter = json!({"status":"closed"});
    let edge = Boundary {
        before: json!("older"),
        at: json!("same"),
        id: json!("r7"),
    };
    let query = materialize(inbox::page_query(filter.clone(), Some(edge)));
    assert_eq!(
        query["where"],
        json!({
            "AND":[filter, {"OR":[
                {"createdAt":{"lt":"older"}},
                {"createdAt":"same","id":{"lt":"r7"}}
            ]}]
        })
    );
}

#[test]
fn linked_email_read_projects_one_field() {
    assert_eq!(
        materialize(inbox::email(json!("r3"))),
        json!({"where":{"id":"r3"}, "select":{"lead":{"select":{"email":true}}}})
    );
}

#[test]
fn grouped_counts_cover_the_whole_inbox() {
    assert_eq!(
        materialize(inbox::group_counts()),
        json!({"by":["status"],"_count":{"_all":true}})
    );
}
