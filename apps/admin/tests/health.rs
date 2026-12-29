use superadmin::health::{
    CACHE_CONTROL, PublicHealth, build_info, format_uptime, public_health, runtime_stats,
    service_check,
};

#[test]
fn keeps_the_environment_and_normalizes_the_optional_build_label() {
    assert_eq!(CACHE_CONTROL, "no-store, max-age=0");
    assert_eq!(build_info(None, None), ("development", None));
    assert_eq!(build_info(Some(""), Some("\u{feff}\t ")), ("", None));
    assert_eq!(
        build_info(Some("production"), Some("\u{feff} build-42 \n")),
        ("production", Some("build-42"))
    );
}

#[test]
fn readiness_is_independent_of_each_intake() {
    let labels = [(true, "configured"), (false, "unconfigured")];
    for (up, status, database, http_status) in
        [(true, "ok", "up", 200), (false, "degraded", "down", 503)]
    {
        for (has_contact, contact) in labels {
            for (has_consent, consent) in labels {
                assert_eq!(
                    public_health(up, has_contact, has_consent, 500.0, 2499.0),
                    PublicHealth {
                        status,
                        database,
                        http_status,
                        contact,
                        consent,
                        uptime: 1.0
                    }
                );
            }
        }
    }
}

#[test]
fn uptime_floors_elapsed_milliseconds_even_when_time_moves_backwards() {
    for (now, seconds) in [
        (0.0, -2.0),
        (1499.0, -1.0),
        (1500.0, 0.0),
        (2499.9, 0.0),
        (2500.0, 1.0),
        (86401500.0, 86400.0),
    ] {
        assert_eq!(
            public_health(false, true, false, 1500.0, now).uptime,
            seconds
        );
    }
}

#[test]
fn service_latency_keeps_fractional_and_negative_milliseconds() {
    assert_eq!(service_check(true, 1.5, 5.75), ("ok", 4.25));
    assert_eq!(service_check(false, 5.75, 1.5), ("error", -4.25));
}

#[test]
fn runtime_rounds_each_memory_field_and_floors_seconds() {
    let mb = 1_048_576.0;
    assert_eq!(
        runtime_stats(mb / 2.0 - 1.0, 1.5 * mb, 2.5 * mb + 1.0, 12.99),
        ([0.0, 2.0, 3.0], 12.0)
    );
    let ([rss, used, total], seconds) = runtime_stats(-0.5 * mb, -1.5 * mb, -1.5 * mb - 1.0, -0.1);
    assert_eq!(rss.to_bits(), (-0.0_f64).to_bits());
    assert_eq!((used, total, seconds), (-1.0, -2.0, -1.0));
    let ([rss, used, total], seconds) =
        runtime_stats(f64::INFINITY, f64::NEG_INFINITY, f64::NAN, f64::NAN);
    assert_eq!((rss, used), (f64::INFINITY, f64::NEG_INFINITY));
    assert!(total.is_nan() && seconds.is_nan());
}

#[test]
fn uptime_uses_the_two_or_three_visible_units() {
    for (seconds, expected) in [
        (-61.25, "-2m -1.25s"),
        (0.0, "0m 0s"),
        (59.5, "0m 59.5s"),
        (60.0, "1m 0s"),
        (3599.0, "59m 59s"),
        (3600.0, "1h 0m"),
        (86399.0, "23h 59m"),
        (86400.0, "1d 0h 0m"),
        (183845.0, "2d 3h 4m"),
    ] {
        assert_eq!(
            format_uptime(seconds, |n| Ok::<_, ()>(n.to_string())).unwrap(),
            expected
        );
    }
    assert_eq!(format_uptime(60.0, |_| Err("number")), Err("number"));
}

#[test]
fn uptime_propagates_the_first_formatter_failure_without_visiting_later_units() {
    // Distinct values make reordering, skipping and retrying a unit observable.
    for (seconds, units) in [
        (183845.0, &[2.0, 3.0, 4.0][..]),
        (11045.0, &[3.0, 4.0]),
        (245.5, &[4.0, 5.5]),
    ] {
        for fail_at in 0..units.len() {
            let mut visited = Vec::new();
            let result = format_uptime(seconds, |value| {
                let index = visited.len();
                visited.push(value);
                if index == fail_at {
                    Err((index, value))
                } else {
                    Ok(value.to_string())
                }
            });
            assert_eq!(result, Err((fail_at, units[fail_at])));
            assert_eq!(visited, units[..=fail_at]);
        }
    }
}
