use serde_json::{json, to_value};
use superadmin::statistics::{expired, has_timestamp, signup, success, unavailable};

#[test]
fn cache_expires_strictly_after_one_minute() {
    for age in [f64::NEG_INFINITY, -1.0, 0.0, 59_999.0, 60_000.0, f64::NAN] {
        assert!(!expired(age));
    }
    for age in [60_000.0_f64.next_up(), 60_001.0, f64::INFINITY] {
        assert!(expired(age));
    }
}

#[test]
fn only_zero_and_nan_are_falsy_numeric_timestamps() {
    for millis in [0.0, -0.0, f64::NAN] {
        assert!(!has_timestamp(millis));
    }
    for millis in [
        -1.0,
        f64::MIN_POSITIVE,
        1.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(has_timestamp(millis));
    }
}

#[test]
fn projection_keeps_total_and_formats_only_present_dates() {
    let absent = signup::<_, ()>("count", false, "null", || panic!()).unwrap();
    assert_eq!(
        absent,
        [("totalUsers", "count"), ("latestSignupAt", "null")]
    );
    let present = signup("count", true, "null", || Ok::<_, ()>("iso")).unwrap();
    assert_eq!(
        present,
        [("totalUsers", "count"), ("latestSignupAt", "iso")]
    );
    assert_eq!(
        signup("count", true, "null", || Err("invalid date")),
        Err("invalid date")
    );
}

#[test]
fn success_sets_only_the_public_cache_header() {
    assert_eq!(
        to_value(success()).unwrap(),
        json!({
            "headers": {"Cache-Control": "public, max-age=30, stale-while-revalidate=60"}
        })
    );
}

#[test]
fn unavailable_returns_a_fixed_body_and_forbids_caching() {
    let (body, init) = unavailable();
    assert_eq!(body, json!({"error":"unavailable"}));
    assert_eq!(
        to_value(init).unwrap(),
        json!({"status":503,"headers":{"Cache-Control":"no-store"}})
    );
}
