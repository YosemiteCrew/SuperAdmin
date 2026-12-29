use serde_json::{json, to_value};
use superadmin::auditchain::{Check, Check::*, Failure, Status, verify};

fn verify_history<E>(mut read: impl FnMut(Check, usize) -> Result<bool, E>) -> Result<Status, E> {
    let mut next = 0;
    verify(|step, index| {
        match step {
            InBounds => {
                assert_eq!(index, next, "visit each entry once and in order");
                next += 1;
            }
            HasOlder | OlderHasHash => assert_eq!(index, next, "read the adjacent older entry"),
            _ => assert_eq!(index + 1, next, "check the current entry"),
        }
        read(step, index)
    })
}

#[test]
fn capped_and_empty_histories_omit_failure_fields() {
    for size in [0, 1, 50, 5000] {
        let result = verify_history::<()>(|step, i| {
            Ok(match step {
                InBounds | HasOlder => i < size,
                HasHash | ContentMatches | OlderHasHash | LinkMatches => true,
                _ => panic!(),
            })
        })
        .unwrap();
        assert_eq!(to_value(result).unwrap(), json!({"length":size}));
    }
}

#[test]
fn hashless_head_checks_for_history_once() {
    for found in [false, true] {
        let mut calls = Vec::new();
        let result = verify_history::<()>(|step, i| {
            calls.push((step, i));
            Ok(match step {
                InBounds => true,
                HasHash => false,
                AnyHash => found,
                _ => panic!(),
            })
        })
        .unwrap();
        assert_eq!(calls, [(InBounds, 0), (HasHash, 0), (AnyHash, 0)]);
        assert_eq!(
            result,
            Status {
                length: 0,
                reason: found.then_some(Failure::HeadUnchained)
            }
        );
    }
}

#[test]
fn legacy_boundary_counts_only_a_genesis_link() {
    for genesis in [false, true] {
        let result = verify_history::<()>(|step, i| {
            Ok(match step {
                InBounds => i < 2,
                OlderHasHash => i == 1,
                Genesis => genesis,
                _ => true,
            })
        })
        .unwrap();
        assert_eq!(result.length, if genesis { 2 } else { 1 });
        assert_eq!(result.reason, (!genesis).then_some(Failure::LinkBroken));
    }
}

#[test]
fn first_failure_stops_before_any_further_read() {
    for (step, reason) in [
        (ContentMatches, Failure::ContentAltered),
        (LinkMatches, Failure::LinkBroken),
    ] {
        let mut failed = false;
        let result = verify_history::<()>(|s, i| {
            assert!(!failed);
            assert!(i <= 2);
            failed = s == step && i == 1;
            Ok(!failed)
        })
        .unwrap();
        assert_eq!(
            result,
            Status {
                length: 1,
                reason: Some(reason)
            }
        );
    }
    assert_eq!(verify(|_, _| Err("read")), Err("read"));
}
