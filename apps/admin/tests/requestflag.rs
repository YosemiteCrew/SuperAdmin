use superadmin::{requestflag::plan, signals};

#[test]
fn ordinary_contact_has_no_marker() {
    assert_eq!(plan(&[], vec![]), None);
}

#[test]
fn preserves_group_and_evidence_order() {
    let flag = plan(
        &["Erasure".into(), "Access".into()],
        vec![vec![0, 1, 2], vec![0]],
    )
    .unwrap();
    assert_eq!(flag.kinds, "Erasure, Access");
    assert_eq!(flag.phrases, [(0, 0), (0, 1), (0, 2), (1, 0)]);
    assert_eq!(flag.separator, ", ");
}

#[test]
fn first_reading_prefills_review_only() {
    for (message, expected) in [
        ("DSAR. Delete my account.", "access"),
        ("DSAR. Delete my account. Forget me.", "erasure"),
        ("Correct my data.", "rectification"),
        ("Withdraw my consent.", "objection"),
    ] {
        let readings = signals::detect("", message);
        let labels = readings
            .iter()
            .map(|s| s.kind.to_owned())
            .collect::<Vec<_>>();
        let groups = readings
            .iter()
            .map(|s| (0..s.phrases.len()).collect())
            .collect();
        let flag = plan(&labels, groups).unwrap();
        let kind = readings[flag.prefill_index].kind;
        assert_eq!(kind, expected);
        assert_eq!(
            format!("{}case_123{}{kind}", flag.contact_prefix, flag.type_prefix),
            format!("/privacy/requests?fromContact=case_123&type={expected}")
        );
    }
}
