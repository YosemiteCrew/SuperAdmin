use superadmin::dashboard::*;

#[test]
fn requests_production_sample_and_limits_rows() {
    let plan = fetch();
    assert_eq!(plan.tenant_id, "public");
    assert_eq!((plan.limit, plan.recent, plan.audit), (100, 5, 8));
    assert!(!plan.demo);
    assert_eq!(plan.missing_email, "—");
}

#[test]
fn queue_distinguishes_missing_clear_and_pending() {
    for (count, value, hint) in [
        (None, "—", "Could not reach the platform backend"),
        (Some(0), "0", "Queue is clear"),
        (Some(3), "3", "Review queue →"),
    ] {
        let stat = approvals(count);
        assert_eq!((stat.value.as_str(), stat.hint), (value, hint));
    }
}

#[test]
fn rolling_window_is_inclusive_and_only_caps_full_samples() {
    let now = 604_800_000.0;
    let sample = signups(now, &[-1.0, 0.0, now + 1.0, f64::NAN], 4, 4);
    assert_eq!(sample.value, "2");
    assert_eq!(sample.label, "New in last 7 days");
    assert!(!sample.empty);
    assert!(signups(now, &[], 0, 0).empty);
    for (n, expected) in [(99, "99"), (100, "100+"), (101, "101")] {
        let result = signups(now, &vec![0.0; n], n, 5);
        assert_eq!(result.value, expected);
    }
    assert_eq!(sample_hint(99), None);
    assert_eq!(
        sample_hint(100).as_deref(),
        Some("Sampled from the 100 newest users")
    );
    assert_eq!(sample_hint(101), None);
    let mut times = [0.0; 100];
    times[0] = -1.0;
    assert_eq!(signups(now, &times, 100, 5).value, "99");
    let mut over = [0.0; 101];
    over[100] = -1.0;
    assert_eq!(signups(now, &over, 101, 5).value, "100");
}

#[test]
fn latest_distinguishes_missing_and_falsy_dates() {
    assert!(!latest(None).hint);
    for ms in [0.0, -0.0, f64::NAN] {
        let result = latest(Some(ms));
        assert!(result.hint);
        assert!(!result.relative);
        assert_eq!(result.placeholder, "—");
    }
    assert!(latest(Some(-1.0)).relative);
}

#[test]
fn signup_age_is_relative_to_the_actual_join_time() {
    let joined = 1_730_123_456_789.0;
    assert_eq!(relative(joined - 1.0, joined).as_deref(), Some("just now"));
    assert_eq!(
        relative(joined + 60_000.0, joined).as_deref(),
        Some("1 min ago")
    );
    assert_eq!(
        relative(joined + 3_600_000.0, joined).as_deref(),
        Some("1 hr ago")
    );
    assert_eq!(relative(joined + 604_800_000.0, joined), None);
}

#[test]
fn relative_uses_whole_units_then_locale() {
    for (elapsed, label) in [
        (-1.0, "just now"),
        (59_999.0, "just now"),
        (60_000.0, "1 min ago"),
        (3_599_999.0, "59 min ago"),
        (3_600_000.0, "1 hr ago"),
        (86_399_999.0, "23 hr ago"),
        (86_400_000.0, "1 day ago"),
        (604_799_999.0, "6 days ago"),
    ] {
        assert_eq!(relative(elapsed, 0.0).as_deref(), Some(label));
    }
    for elapsed in [604_800_000.0, f64::INFINITY, f64::NAN] {
        assert_eq!(relative(elapsed, 0.0), None);
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn initials_use_ascii_local_parts() {
    for (input, expected) in [
        ("", "?"),
        ("a", "A"),
        ("ab", "AB"),
        ("aB.7-z@xy", "A7"),
        ("éK_9!!z", "9Z"),
        ("@xy", "?"),
    ] {
        assert_eq!(initials(&units(input)), expected);
    }
    assert_eq!(initials(&[97, 0xd800, 98]), "AB");
}

#[test]
fn tones_wrap_by_code_unit() {
    assert_eq!(tone(&[0xd800]), 0);
    assert_eq!(tone(&[0xd801]), 1);
    assert_eq!(tone(&units("🚀abcXYZ123456")), 0);
}

#[test]
fn methods_keep_first_index_of_each_exact_id() {
    let ids = [
        units("a"),
        units("A"),
        units("a"),
        vec![0xd800],
        vec![0xd801],
        vec![0xd800],
    ];
    assert_eq!(methods(&ids), [0, 1, 3, 4]);
    assert!(methods(&[]).is_empty());
}
