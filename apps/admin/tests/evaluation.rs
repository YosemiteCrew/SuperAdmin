use superadmin::evaluation::{
    Source, parse_answer, plausibility_state, probability_status, status_detail,
};

#[test]
fn thresholds_are_inclusive_and_pass_takes_priority() {
    for (p, pass, warn, expected) in [
        (0.8, 0.8, 0.4, "pass"),
        (0.4, 0.8, 0.4, "warn"),
        (0.39, 0.8, 0.4, "fail"),
        (0.5, 0.3, 0.6, "pass"),
        (0.4, f64::NAN, 0.4, "warn"),
        (f64::NAN, 0.8, 0.4, "fail"),
        (f64::INFINITY, f64::INFINITY, 0.4, "pass"),
        (f64::NEG_INFINITY, 0.8, -1.0, "fail"),
    ] {
        assert_eq!(
            probability_status::<()>(Some(p), Some(pass), Some(warn), |_| panic!()),
            Ok(expected)
        );
    }
}

#[test]
fn comparisons_are_lazy_and_propagate_exceptions() {
    let mut reads = vec![];
    let result = probability_status(None, Some(0.8), Some(0.4), |index| {
        reads.push(index);
        if index == 0 { Ok(false) } else { Err("stop") }
    });
    assert_eq!(reads, [0, 1]);
    assert_eq!(result, Err("stop"));
    assert_eq!(
        probability_status::<()>(Some(1.0), Some(0.8), None, |_| panic!()),
        Ok("pass")
    );
}

#[test]
fn details_match_exactly() {
    assert_eq!(
        status_detail("pass"),
        Some("Live, and the page appears to be the business's own site.")
    );
    assert_eq!(
        status_detail("warn"),
        Some("Live, but it is unclear if this is the business's official site.")
    );
    assert_eq!(
        status_detail("fail"),
        Some("Live, but it does not look like this business's site.")
    );
    assert_eq!(status_detail("Pass"), None);
}

#[test]
fn state_reads_only_the_ordered_identity_fields() {
    use Source::*;
    let expected = [
        (Organization, "type"),
        (Organization, "subType"),
        (Organization, "website"),
        (Address, "city"),
        (Address, "country"),
        (Organization, "healthAndSafetyCertNo"),
        (Organization, "animalWelfareComplianceCertNo"),
        (Organization, "fireAndEmergencyCertNo"),
    ];
    let mut reads = vec![];
    let fields = plausibility_state(" raw ", |source, key| {
        reads.push((source, key));
        Ok::<_, ()>((key != "website").then_some(key))
    })
    .unwrap();
    assert_eq!(reads, expected);
    assert_eq!(fields[0], ("name", Some(" raw ")));
    for ((_, key), field) in expected.into_iter().zip(&fields[1..]) {
        assert_eq!(*field, (key, (key != "website").then_some(key)));
    }
    let mut stopped = vec![];
    let failed = plausibility_state("", |_, key| {
        stopped.push(key);
        if key == "city" { Err("stop") } else { Ok(None) }
    });
    assert_eq!(failed, Err("stop"));
    assert_eq!(stopped, ["type", "subType", "website", "city"]);
}

#[test]
fn score_rounds_ties_up_and_rejects_invalid_before_reading() {
    for (score, index) in [
        (-0.5, 0),
        (-0.0, 0),
        (0.5_f64.next_down(), 0),
        (0.5, 1),
        (1.5, 2),
        (2.5, 3),
        (3.5_f64.next_down(), 3),
    ] {
        let result = parse_answer(Some(score), 4, |i| {
            assert_eq!(i, index);
            Ok::<_, ()>(Some(1.25))
        });
        assert_eq!(result, Ok(Some((index, 1.25))));
    }
    for score in [
        None,
        Some((-0.5_f64).next_down()),
        Some(3.5),
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
    ] {
        assert_eq!(parse_answer::<()>(score, 4, |_| panic!()), Ok(None));
    }
    assert_eq!(parse_answer::<()>(Some(1.0), 1, |_| panic!()), Ok(None));
}

#[test]
fn probability_preserves_finite_values_and_defaults_to_zero() {
    for value in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
    ] {
        assert_eq!(
            parse_answer(Some(2.0), 4, |_| Ok::<_, ()>(value)),
            Ok(Some((2, 0.0)))
        );
    }
    for value in [-0.0, -0.75, 2.0, f64::MAX] {
        let (_, p) = parse_answer(Some(1.0), 4, |_| Ok::<_, ()>(Some(value)))
            .unwrap()
            .unwrap();
        assert_eq!(p.to_bits(), value.to_bits());
    }
    assert_eq!(parse_answer(Some(0.5), 4, |_| Err("stop")), Err("stop"));
}
