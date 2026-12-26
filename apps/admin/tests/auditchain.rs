use serde_json::{json, to_value};
use superadmin::auditchain::{Check::*, Failure, Status, verify};

#[test]
fn capped_and_empty_histories_omit_failure_fields() {
    for size in [0, 1, 50, 5000] {
        let result = verify::<()>(|step, i| {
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
        let result = verify::<()>(|step, i| {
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
        let result = verify::<()>(|step, i| {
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
        let result = verify::<()>(|s, i| {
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
