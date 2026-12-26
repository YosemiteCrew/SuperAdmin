use superadmin::analyticspage::{
    Methods, peak, percentage, recent, sample_hint, trend, verification, width,
};

#[test]
fn sample_hint_requires_exact_cap() {
    assert_eq!(sample_hint(499), None);
    assert_eq!(
        sample_hint(500).as_deref(),
        Some("Based on the 500 newest users")
    );
    assert_eq!(sample_hint(501), None);
}

#[test]
fn rolling_windows_include_cutoff_and_future() {
    let times = [
        -604800001.0,
        -604800000.0,
        -2592000000.0,
        -2592000001.0,
        1.0,
        f64::NAN,
    ];
    assert_eq!(recent(&times, 0.0, 7), 2);
    assert_eq!(recent(&times, 0.0, 30), 4);
}

#[test]
fn verification_rounds_only_with_password_accounts() {
    assert_eq!(verification(0, 0), ("N/A".into(), None));
    assert_eq!(
        verification(1, 8),
        ("13%".into(), Some("1 of 8 email accounts".into()))
    );
    assert_eq!(percentage(2, 3).as_deref(), Some("67%"));
    assert_eq!(percentage(0, 3).as_deref(), Some("0%"));
}

#[test]
fn methods_count_once_per_user_and_keep_tie_order() {
    let mut methods = Methods::default();
    methods.add([
        (0, vec![0xd800]),
        (1, vec![0xd800]),
        (2, vec![0xd801]),
        (3, vec![65]),
    ]);
    methods.add([(4, vec![65])]);
    assert_eq!(methods.ranked(), [(3, 2), (0, 1), (2, 1)]);
}

#[test]
fn trend_is_half_open_with_fixed_day_lengths() {
    let days = trend(
        &[
            -1123200001.0,
            -1123200000.0,
            -1.0,
            0.0,
            86399999.0,
            86400000.0,
        ],
        0.0,
    );
    assert_eq!(days.len(), 14);
    assert_eq!(days[0], (-1123200000.0, 1));
    assert_eq!(days[12], (-86400000.0, 1));
    assert_eq!(days[13], (0.0, 2));
}

#[test]
fn earliest_positive_peak_wins() {
    assert_eq!(peak(&trend(&[], 0.0)), None);
    assert_eq!(peak(&[(0.0, 1), (1.0, 3), (2.0, 3)]), Some(1));
}

#[test]
fn bar_width_keeps_fractional_percentages() {
    assert_eq!(width(0, 0), 0.0);
    assert_eq!(width(1, 3), 33.33333333333333);
}
