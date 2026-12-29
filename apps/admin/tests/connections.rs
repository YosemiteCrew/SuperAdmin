use superadmin::connections::{Provider, Start, expiry, lifetime, query};

#[test]
fn origin_precedes_provider_setup() {
    for (provider, pkce, path, missing) in [
        (
            Provider::Instagram,
            false,
            "/api/social/instagram",
            "Instagram posting is not configured",
        ),
        (
            Provider::TikTok,
            true,
            "/api/social/tiktok",
            "TikTok posting is not configured",
        ),
    ] {
        assert!(matches!(
            provider.start(false),
            Start::Refuse {
                status: 403,
                error: "Cross-origin request refused"
            }
        ));
        let Start::Begin {
            cookie,
            pkce: use_pair,
            unavailable,
            status,
        } = provider.start(true)
        else {
            panic!()
        };
        assert_eq!((use_pair, unavailable, status), (pkce, missing, 503));
        assert_eq!(cookie.path, path);
        assert!(cookie.secure && cookie.http_only);
        assert_eq!(cookie.same_site, "lax");
    }
}

#[test]
fn completion_preserves_provider_fields() {
    for (provider, connected, prefix, label) in [
        (Provider::Instagram, "instagram", "instagram:", "Instagram"),
        (Provider::TikTok, "1", "tiktok:", "TikTok"),
    ] {
        let plan = provider.completion();
        assert_eq!(plan.success.connected, connected);
        let Start::Begin { cookie, .. } = provider.start(true) else {
            panic!()
        };
        assert_eq!(plan.path, cookie.path);
        assert_eq!(plan.path, format!("/api/social/{}", label.to_lowercase()));
        assert_eq!((plan.prefix, plan.label), (prefix, label));
        assert_eq!(plan.failure, format!("{label} authorization failed"));
        assert_eq!(plan.unconfigured.error, "unconfigured");
        assert_eq!(plan.mismatch.error, "state_mismatch");
        assert_eq!(plan.exchange_error.error, "exchange_failed");
        assert_eq!(
            (plan.action, plan.target_type),
            ("social.connect", "social_account")
        );
    }
}

#[test]
fn requires_both_query_fields() {
    assert_eq!(query(true, true), None);
    for (code, state) in [(false, false), (false, true), (true, false)] {
        assert_eq!(query(code, state), Some("missing_code"));
    }
}

#[test]
fn lifetime_boundary_and_units() {
    for seconds in [-1.0, 0.0, -0.0] {
        assert_eq!(lifetime(seconds), Some("token_without_lifetime"));
    }
    assert_eq!(lifetime(0.5), None);
    assert_eq!(lifetime(f64::NAN), None);
    assert_eq!(expiry(21.0, 0.5), 521.0);
    assert!(expiry(0.0, f64::NAN).is_nan());
}
