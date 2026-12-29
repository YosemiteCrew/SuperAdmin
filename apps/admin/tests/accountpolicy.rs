use superadmin::accountpolicy::*;

#[test]
fn unavailable_lookup_protects_without_confirming() {
    for configured in [false, true] {
        for verified in [false, true] {
            let policy = bootstrap_policy(false, configured, verified);
            assert!(policy.protected);
            assert!(!policy.confirmed);
        }
    }
}

#[test]
fn confirmation_needs_both_configuration_and_verification() {
    for (configured, verified, expected) in [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        let policy = bootstrap_policy(true, configured, verified);
        assert_eq!(policy.confirmed, expected);
        assert_eq!(policy.protected, expected);
    }
}

#[test]
fn self_and_protected_targets_are_excluded() {
    assert!(!can_change_account(true, false));
    assert!(!can_change_account(true, true));
    assert!(!can_change_account(false, true));
    assert!(can_change_account(false, false));
}

#[test]
fn role_list_requires_success_and_checks_the_length_before_mapping() {
    assert!(!check_role_holders(false, 2.0));
    for count in [-1.0, 0.0, 1.0] {
        assert!(!check_role_holders(true, count));
    }
    for count in [1.5, 2.0, f64::NAN] {
        assert!(check_role_holders(true, count));
    }
}

#[test]
fn one_confirmed_holder_is_required_in_any_position() {
    assert!(!has_confirmed_holder(&[]));
    assert!(!has_confirmed_holder(&[false, false]));
    assert!(has_confirmed_holder(&[true, false]));
    assert!(has_confirmed_holder(&[false, true]));
}
