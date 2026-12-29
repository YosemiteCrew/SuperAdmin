use serde_json::json;
use superadmin::authroute::{Window, cache_fallback, check, expirations, rejection};

#[test]
fn counts_blocked_attempts_without_moving_the_deadline() {
    let mut entry = None;
    for n in 1..=25 {
        let result = check(100.0, entry, 100.0);
        assert_eq!(result.allowed, n <= 20);
        assert_eq!(result.remaining, f64::from((20 - n).max(0)));
        assert_eq!(result.reset_ms, 60100.);
        assert_eq!(result.window.count, f64::from(n));
        entry = Some(result.window);
    }
}

#[test]
fn strict_reset_and_wall_clock_rollback() {
    let entry = || {
        Some(Window {
            start: 100.,
            count: 20.,
        })
    };
    for now in [-1., 100., 60100.] {
        let result = check(now, entry(), 100.);
        assert!(!result.allowed);
        assert_eq!(result.reset_ms, 60100.);
    }
    let fresh = check(60101., entry(), 100.);
    assert!(fresh.allowed);
    assert_eq!(fresh.window.count, 1.);
    assert_eq!(fresh.window.start, 60101.);
    assert_eq!(fresh.remaining, 19.);
    assert_eq!(fresh.reset_ms, 120101.);
}

#[test]
fn sweep_after_two_windows_only() {
    for now in [-100., 0., 120000.] {
        assert_eq!(check(now, None, 0.).sweep_ms, None);
    }
    assert_eq!(check(120001., None, 0.).sweep_ms, Some(120000.));
    assert_eq!(check(120001., None, f64::INFINITY).sweep_ms, None);
}

#[test]
fn retry_preserves_rounding_and_response_shape() {
    for (now, seconds) in [
        (0., 60.),
        (1., 60.),
        (59999., 1.),
        (60000., 0.),
        (61001., -1.),
    ] {
        let plan = rejection(true, 60000., now);
        assert_eq!(plan.status, 429);
        assert_eq!(plan.retry_seconds, seconds);
        assert_eq!(
            serde_json::to_value(plan.body).unwrap(),
            json!({"message":"Too many requests"})
        );
    }
    assert_eq!(
        serde_json::to_value(rejection(false, 1., 0.).body).unwrap(),
        json!({"error":"Too many requests"})
    );
}

#[test]
fn cache_only_when_missing() {
    assert_eq!(cache_fallback(true), None);
    assert_eq!(
        cache_fallback(false),
        Some("no-cache, no-store, max-age=0, must-revalidate")
    );
}

#[test]
fn exact_signout_path_and_order() {
    for path in [
        "",
        "/api/auth/signout/",
        "/api/auth/Signout",
        "/signout",
        "/api/auth/signout-extra",
    ] {
        assert!(expirations(path).is_none());
    }
    let names = [
        "sAccessToken",
        "sRefreshToken",
        "sFrontToken",
        "sAntiCsrf",
        "st-last-access-token-update",
    ];
    assert_eq!(
        expirations("/api/auth/signout").unwrap(),
        names.map(|n| format!("{n}=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/; HttpOnly"))
    );
}
