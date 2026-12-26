use superadmin::orgdetail::{plan, top_actions};

#[test]
fn default_links_and_flags_are_exact() {
    let p = plan("true", " 1", "");
    assert!(!p.demo && !p.corroborate);
    assert_eq!(p.environment_query, "");
    assert_eq!(p.checks_query, "?checks=1");
    assert_eq!(p.activity_limit, 50);
    assert!(plan("", "1", "").corroborate);
}

#[test]
fn only_checks_link_carries_demo() {
    let p = plan("1", "", "development");
    assert!(p.demo && !p.corroborate);
    assert_eq!(p.environment_query, "?env=development");
    assert_eq!(p.checks_query, "?checks=1&demo=1&env=development");
    assert_eq!(
        plan("", "1", "development").checks_query,
        "?checks=1&env=development"
    );
}

#[test]
fn activity_keeps_first_seen_order_at_cutoff() {
    assert!(top_actions(&[]).is_empty());
    let entries = [5, 2, 0, 1, 4, 3, 4, 3, 3].map(|key| (key, key));
    assert_eq!(top_actions(&entries), [(3, 3), (4, 2), (5, 1), (2, 1)]);
    assert_eq!(top_actions(&[(1, 1), (2, 1)]), [(2, 2), (1, 1)]);
}
