use superadmin::bulkusers::{
    Action, Counts, Observation::*, Outcome, Step::*, count, first, selection,
};

#[test]
fn bounds_before_reading_and_keeps_first_utf16_identity() {
    let rejected = selection::<u32, ()>(21, 20, |_| panic!("oversized batch was inspected"));
    assert_eq!(rejected, Ok(vec![]));
    let ids = [
        None,
        Some(vec![]),
        Some(vec![0xd800]),
        Some(vec![0xd801]),
        Some(vec![0xd800]),
        Some(vec![32]),
    ];
    let result = selection::<_, ()>(6, 6, |index| {
        Ok(ids[index as usize].clone().map(|key| (key, index)))
    });
    assert_eq!(result, Ok(vec![2, 3, 5]));
    assert_eq!(selection::<u32, _>(1, 1, |_| Err("read")), Err("read"));
}

#[test]
fn protects_self_and_requires_a_negative_bootstrap_check() {
    for action in [Action::Disable, Action::Delete] {
        assert_eq!(first(action, true), Skipped);
        assert_eq!(first(action, false).after(Yes), Skipped);
        assert_eq!(first(action, false).after(Other), Skipped);
    }
    assert_eq!(first(Action::Disable, false).after(No), Disable);
    assert_eq!(first(Action::Delete, false).after(No), Lookup);
}

#[test]
fn enable_only_clears_numeric_metadata_even_for_the_actor() {
    for is_actor in [true, false] {
        assert_eq!(first(Action::Enable, is_actor), ReadMetadata);
    }
    for value in [Yes, No, Other] {
        assert_eq!(ReadMetadata.after(value), Skipped);
    }
    assert_eq!(ReadMetadata.after(Number), Enable);
    assert_eq!(Enable.after(Other), AuditEnable);
    assert_eq!(AuditEnable.after(Other), Done);
}

#[test]
fn retries_revocation_without_repeating_the_disable_audit() {
    assert_eq!(Disable.after(Yes), AuditDisable);
    assert_eq!(AuditDisable.after(Other), Revoke);
    assert_eq!(Disable.after(No), Revoke);
    assert_eq!(Revoke.after(Other), Done);
}

#[test]
fn label_failure_does_not_mean_account_absence() {
    assert_eq!(Lookup.after(No), Skipped);
    assert_eq!(Lookup.after(Yes), Delete);
    assert_eq!(Lookup.after(Other), Delete);
    assert_eq!(Delete.after(Other), AuditDelete);
    assert_eq!(AuditDelete.after(Other), Done);
}

#[test]
fn counts_refusals_separately_from_failures() {
    assert_eq!(count(vec![]), Counts::default());
    assert_eq!(
        count(vec![
            Outcome::Done,
            Outcome::Failed,
            Outcome::Skipped,
            Outcome::Failed,
            Outcome::Skipped,
            Outcome::Failed
        ]),
        Counts {
            done: 1,
            skipped: 2,
            failed: 3
        }
    );
}
