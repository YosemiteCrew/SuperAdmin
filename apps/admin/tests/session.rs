use superadmin::session::{
    AccessStep::*, Evidence::*, Gate, RoleEvidence, RoleStep::*, SessionStep::*,
};

#[test]
fn inspect_subject_only_for_error_free_present_payload() {
    for present in [false, true] {
        for failed in [false, true] {
            for payload in [false, true] {
                let step = Session {
                    present,
                    failed,
                    payload,
                }
                .decide();
                let expected = match (present, failed, payload) {
                    (false, _, _) => SignIn,
                    (true, false, true) => ReadSubject,
                    _ => Retry,
                };
                assert_eq!(step, expected);
            }
        }
    }
}

#[test]
fn origin_precedes_factors() {
    assert_eq!(Subject { valid: false }.decide(), Retry);
    assert_eq!(Subject { valid: true }.decide(), CheckOrigin);
    assert_eq!(Origin { matched: false }.decide(), Retry);
    assert_eq!(Origin { matched: true }.decide(), ReadFactors);
}

#[test]
fn explicit_role_precedes_bootstrap() {
    assert_eq!(RoleEvidence::Assigned { held: true }.decide(), Confirmed);
    assert_eq!(RoleEvidence::Assigned { held: false }.decide(), Lookup);
    assert_eq!(RoleEvidence::Bootstrap { verified: false }.decide(), Denied);
    assert_eq!(RoleEvidence::Bootstrap { verified: true }.decide(), Grant);
}

#[test]
fn factor_and_role_failures_have_distinct_destinations() {
    assert_eq!(
        Gate::Factors { complete: false }.decide(),
        Redirect {
            path: "/auth/mfa/totp"
        }
    );
    assert_eq!(Gate::Factors { complete: true }.decide(), CheckRole);
    assert_eq!(
        Gate::Role { confirmed: false }.decide(),
        Redirect { path: "/forbidden" }
    );
    assert_eq!(Gate::Role { confirmed: true }.decide(), CheckAccount);
}

#[test]
fn blocked_account_requires_revocation() {
    assert_eq!(Gate::Account { blocked: true }.decide(), RevokeAndRetry);
    assert_eq!(Gate::Account { blocked: false }.decide(), Allow);
}

#[test]
fn incomplete_evidence_is_rejected() {
    assert!(
        serde_json::from_str::<Gate>(r#"{"stage":"account","blocked":false,"extra":true}"#)
            .is_err()
    );
    for input in [
        r#"{"stage":"session","present":true,"payload":true}"#,
        r#"{"stage":"subject"}"#,
        r#"{"stage":"origin","matched":1}"#,
    ] {
        assert!(serde_json::from_str::<superadmin::session::Evidence>(input).is_err());
    }
    assert!(serde_json::from_str::<RoleEvidence>(r#"{"stage":"bootstrap"}"#).is_err());
    assert!(serde_json::from_str::<Gate>(r#"{"stage":"account"}"#).is_err());
}
