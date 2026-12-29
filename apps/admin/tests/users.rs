use superadmin::users::{export_page, is_mobile, methods, parse_filter};

#[test]
fn exports_every_requested_page_and_accepts_a_full_last_page() {
    for completed in 0..200 {
        let page = export_page(completed, completed != 0).unwrap().unwrap();
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::json!({"tenantId":"public","limit":250})
        );
        assert_eq!(export_page(completed + 1, false), Ok(None));
    }
    for completed in [200, 201] {
        assert_eq!(
            export_page(completed, true),
            Err("User export exceeded its pagination safety limit")
        );
    }
}

#[test]
fn selects_sign_in_methods_before_paging_the_directory() {
    for value in ["all", "business", "mobile"] {
        assert_eq!(parse_filter(value), value);
    }
    for value in ["", "mobile ", "BUSINESS", "unknown"] {
        assert_eq!(parse_filter(value), "all");
    }
    assert_eq!(
        methods("mobile"),
        Some(["passwordless", "thirdparty"].as_slice())
    );
    assert_eq!(methods("business"), Some(["emailpassword"].as_slice()));
    assert_eq!(methods("all"), None);
    assert_eq!(methods("other"), None);
}

#[test]
fn recognizes_mixed_accounts_without_changing_their_methods() {
    assert!(!is_mobile(&[]));
    assert!(!is_mobile(&["emailpassword".into(), "other".into()]));
    assert!(is_mobile(&["passwordless".into()]));
    assert!(is_mobile(&["emailpassword".into(), "thirdparty".into()]));
}
