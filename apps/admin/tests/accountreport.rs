use serde_json::{json, to_value};
use superadmin::accountreport::{first_methods, report, unreadable};

#[test]
fn missing_account_has_no_reads() {
    assert!(report(false).is_none());
}

#[test]
fn report_keeps_section_order_and_audit_bounds() {
    assert_eq!(
        to_value(report(true)).unwrap(),
        json!({
            "sections": ["metadata", "roles", "activeSessionCount", "auditTrail"],
            "auditLimit": 250,
            "auditOrder": ["asTarget", "asActor"]
        })
    );
}

#[test]
fn methods_keep_first_occurrence_per_collection() {
    assert!(first_methods(&[]).is_empty());
    assert_eq!(first_methods(&[8, 2, 8, 5, 2]), [0, 1, 3]);
    assert_eq!(first_methods(&[2, 2, 8]), [0, 2]);
}

#[test]
fn section_failure_has_only_public_message() {
    assert_eq!(
        to_value(unreadable()).unwrap(),
        json!({
            "error": "This section could not be read at export time."
        })
    );
}
