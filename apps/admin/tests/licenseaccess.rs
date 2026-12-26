use superadmin::licenseaccess::{
    Check::{self, *},
    Decision::{self, *},
    authorize, lookup,
};

const DENIED: Decision = Deny {
    status: 401,
    error: "Unauthorized",
};

#[test]
fn configuration_precedes_bearer_and_verification() {
    assert_eq!(
        lookup(false, |_| -> Result<bool, ()> { panic!() }),
        Ok(Deny {
            status: 503,
            error: "AP signing not configured"
        })
    );
}

#[test]
fn only_a_verified_bearer_requests_a_lookup() {
    for (failed, expected, decision) in [
        (Some(Bearer), vec![Bearer], DENIED),
        (Some(Verify), vec![Bearer, Verify], DENIED),
        (None, vec![Bearer, Verify], Lookup),
    ] {
        let mut reads = vec![];
        let plan = lookup(true, |step| {
            reads.push(step);
            Ok::<_, ()>(Some(step) != failed)
        });
        assert_eq!(plan, Ok(decision));
        assert_eq!(reads, expected);
    }
}

#[test]
fn missing_or_revoked_rows_skip_subject_reads() {
    for found in [false, true] {
        let mut reads = vec![];
        let plan = authorize(found, |step| {
            reads.push(step);
            Ok::<_, ()>(step != Unrevoked)
        });
        assert_eq!(plan, Ok(DENIED));
        assert_eq!(reads, if found { vec![Unrevoked] } else { vec![] });
    }
}

#[test]
fn both_subject_fields_must_match_in_order() {
    for org in [false, true] {
        for domain in [false, true] {
            let mut reads = vec![];
            let plan = authorize(true, |step| {
                reads.push(step);
                Ok::<_, ()>(match step {
                    Unrevoked => true,
                    Organization => org,
                    Domain => domain,
                    _ => panic!(),
                })
            });
            assert_eq!(plan, Ok(if org && domain { Accept } else { DENIED }));
            assert_eq!(
                reads,
                if org {
                    vec![Unrevoked, Organization, Domain]
                } else {
                    vec![Unrevoked, Organization]
                }
            );
        }
    }
}

#[test]
fn adapter_errors_stop_the_current_phase() {
    for failed in [Bearer, Verify, Unrevoked, Organization, Domain] {
        let mut calls = vec![];
        let check = |step: Check| {
            calls.push(step);
            if step == failed { Err(step) } else { Ok(true) }
        };
        let result = match failed {
            Bearer | Verify => lookup(true, check),
            _ => authorize(true, check),
        };
        assert_eq!(result, Err(failed));
        assert_eq!(calls.last(), Some(&failed));
    }
}
