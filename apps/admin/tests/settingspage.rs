use superadmin::settingspage::*;

#[test]
fn session_selection_keeps_source_order_and_skips_missing_entries() {
    assert!(session_indices(&[]).is_empty());
    assert!(session_indices(&[false, false]).is_empty());
    assert_eq!(
        session_indices(&[false, true, true, false, true]),
        [1, 2, 4]
    );
}

#[test]
fn device_status_distinguishes_failure_from_an_empty_result() {
    assert_eq!(device_label(None), "Status unavailable");
    assert_eq!(device_label(Some(0)), "No verified device");
    assert_eq!(device_label(Some(1)), "1 verified device");
    assert_eq!(device_label(Some(12)), "12 verified devices");
}

#[test]
fn admin_verb_agrees_only_with_exactly_one() {
    assert_eq!(admin_label(1.0), "account holds");
    for count in [0.0, 1.5, 2.0, f64::NAN] {
        assert_eq!(admin_label(count), "accounts hold");
    }
}

#[test]
fn bootstrap_fallback_is_hidden_for_a_populated_list() {
    assert_eq!(
        bootstrap_placeholder(0.0),
        Some("None configured (set SUPERADMIN_BOOTSTRAP_EMAILS).")
    );
    assert_eq!(bootstrap_placeholder(1.0), None);
    assert_eq!(bootstrap_placeholder(2.0), None);
}
