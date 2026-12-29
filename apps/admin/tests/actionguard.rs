use superadmin::actionguard::{
    Decision::*,
    Stage::{self, *},
    action_guard,
};

const CHECKS: [(Stage, bool); 6] = [
    (Session, true),
    (Present, true),
    (Panel, true),
    (Mfa, true),
    (Role, true),
    (Enabled, true),
];

#[test]
fn lookup_requires_all_checks_in_order() {
    for (i, (next, _)) in CHECKS.into_iter().enumerate() {
        assert_eq!(action_guard(&CHECKS[..i]), Check { next });
    }
    assert_eq!(action_guard(&CHECKS), Check { next: Lookup });
}

#[test]
fn first_failure_determines_the_response() {
    for (i, (status, error)) in [
        (500, "Session error"),
        (401, "Unauthorized"),
        (401, "Unauthorized"),
        (403, "Second factor required"),
        (403, "Forbidden"),
        (403, "Account disabled"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut checks = CHECKS;
        checks[i..].iter_mut().for_each(|check| check.1 = false);
        assert_eq!(action_guard(&checks), Deny { status, error });
    }
}

#[test]
fn mismatched_and_extra_evidence_is_rejected() {
    for i in 0..=CHECKS.len() {
        for stage in [Session, Present, Panel, Mfa, Role, Enabled, Lookup] {
            if CHECKS.get(i) == Some(&(stage, true)) {
                continue;
            }
            let mut checks = CHECKS[..i].to_vec();
            checks.push((stage, true));
            assert_eq!(
                action_guard(&checks),
                Deny {
                    status: 500,
                    error: "Session error"
                }
            );
        }
    }
}
