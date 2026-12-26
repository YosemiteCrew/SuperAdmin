use superadmin::mailverification::{
    Action, AfterCheck, accepted, after_check, changed, target, tenant_index, use_default,
};

#[test]
fn only_existing_accounts_start_an_operation() {
    for verified in [true, false] {
        assert_eq!(target(false, verified), None);
    }
    assert_eq!(target(true, true), Some(Action::CreateToken));
    assert_eq!(target(true, false), Some(Action::CheckVerified));
}

#[test]
fn only_email_methods_read_the_first_tenant() {
    assert_eq!(tenant_index(false), None);
    assert_eq!(tenant_index(true), Some(0));
}

#[test]
fn missing_or_null_tenants_use_the_default() {
    assert!(use_default(false, true));
    assert!(use_default(true, false));
    assert!(!use_default(false, false));
}

#[test]
fn only_exact_success_advances_verification() {
    assert!(accepted(Some("OK")));
    for status in [
        None,
        Some("ok"),
        Some("OK "),
        Some("EMAIL_ALREADY_VERIFIED_ERROR"),
        Some("EMAIL_VERIFICATION_INVALID_TOKEN_ERROR"),
        Some("ＯＫ"),
    ] {
        assert!(!accepted(status));
    }
}

#[test]
fn clearing_requires_a_positive_check() {
    assert_eq!(after_check(false), AfterCheck::Unchanged);
    assert_eq!(after_check(true), AfterCheck::Clear);
}

#[test]
fn only_a_completed_change_counts() {
    assert!(!changed(&[]));
    assert!(!changed(&[None, Some(false)]));
    assert!(changed(&[Some(false), Some(true), None]));
    assert!(changed(&[Some(true), Some(false)]));
}
