use superadmin::adoption::{Stats, count, eligible, stats};

#[test]
fn rejected_results_never_read_the_response() {
    for state in ["rejected", "FULFILLED", ""] {
        assert_eq!(eligible(state, || Err("unexpected read")), Ok(false));
    }
}

#[test]
fn fulfilled_results_require_exact_success_and_propagate_read_errors() {
    for (status, expected) in [("OK", true), ("ok", false), ("OK ", false), ("", false)] {
        assert_eq!(
            eligible("fulfilled", || Ok::<_, ()>(status.into())),
            Ok(expected)
        );
    }
    assert_eq!(eligible("fulfilled", || Err("invalid")), Err("invalid"));
}

#[test]
fn counts_each_positive_row_once_in_sample_order() {
    let devices: &[&[bool]] = &[&[], &[false, true, true], &[false], &[true]];
    let mut reads = Vec::new();
    let enabled = count(devices.len() as u32, |index| {
        reads.push(index);
        Ok::<_, ()>(devices[index as usize].contains(&true))
    });
    assert_eq!(enabled, Ok(2));
    assert_eq!(reads, [0, 1, 2, 3]);
}

#[test]
fn malformed_row_stops_the_sample_at_the_first_error() {
    let mut reads = Vec::new();
    let result = count(4, |index| {
        reads.push(index);
        if index == 1 {
            Err("malformed")
        } else {
            Ok(true)
        }
    });
    assert_eq!(result, Err("malformed"));
    assert_eq!(reads, [0, 1]);
}

#[test]
fn empty_and_all_negative_samples_keep_their_own_totals() {
    assert_eq!(count(0, |_| Err("unexpected read")), Ok(0));
    assert_eq!(
        Stats::default(),
        Stats {
            enabled: 0,
            total: 0.0,
            percentage: 0.0
        }
    );
    assert_eq!(
        stats(0, 10.0, 10.0),
        Stats {
            enabled: 0,
            total: 10.0,
            percentage: 0.0
        }
    );
}

#[test]
fn percentages_round_after_division_and_multiplication() {
    for (enabled, total, percentage) in [
        (1, 3.0, 33.0),
        (2, 3.0, 67.0),
        (1, 8.0, 13.0),
        (5, 8.0, 63.0),
        (1, 7.0, 14.0),
        (99, 100.0, 99.0),
        (23, 40.0, 57.0),
        (3, 3.0, 100.0),
    ] {
        assert_eq!(
            stats(enabled, total, total),
            Stats {
                enabled,
                total,
                percentage
            }
        );
    }
}
