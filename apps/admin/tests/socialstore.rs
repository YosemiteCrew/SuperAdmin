use superadmin::socialstore::{
    Provider::{Instagram, TikTok},
    Renewal::{Keep, Reconnect, Renew},
    duration_ms, stored,
};

#[test]
fn only_nonempty_strings_open_but_any_present_entry_can_be_cleared() {
    for (absent, length, open, clear) in [
        (true, 0.0, false, false),
        (false, 0.0, false, true),
        (false, 1.0, true, true),
    ] {
        assert_eq!(stored(false, absent, length), open);
        assert_eq!(stored(true, absent, length), clear);
    }
}

#[test]
fn validation_stops_at_the_first_invalid_or_throwing_field() {
    for (provider, names, numbers) in [
        (
            TikTok,
            &[
                "openId",
                "accessToken",
                "refreshToken",
                "expiresAt",
                "refreshExpiresAt",
            ][..],
            2,
        ),
        (
            Instagram,
            &["userId", "username", "accessToken", "expiresAt"][..],
            1,
        ),
    ] {
        for stop in 0..=names.len() {
            for throws in [false, true] {
                let mut seen = Vec::new();
                let result = provider.valid(|field| {
                    let i = seen.len();
                    seen.push(field.to_owned());
                    if i == stop {
                        if throws {
                            return Err("getter");
                        }
                        return Ok("undefined".to_owned());
                    }
                    Ok(if i < names.len() - numbers {
                        "string"
                    } else {
                        "number"
                    }
                    .to_owned())
                });
                assert_eq!(seen, &names[..(stop + 1).min(names.len())]);
                assert_eq!(
                    result,
                    if stop == names.len() {
                        Ok(true)
                    } else if throws {
                        Err("getter")
                    } else {
                        Ok(false)
                    }
                );
            }
        }
    }
}

#[test]
fn renewal_checks_the_correct_deadline_only_inside_the_inclusive_margin() {
    for (provider, margin, field) in [
        (TikTok, 300_000.0, "refreshExpiresAt"),
        (Instagram, 604_800_000.0, "expiresAt"),
    ] {
        for (remaining, answer, expected) in [
            (margin + 1.0, None, Ok(Keep)),
            (f64::INFINITY, None, Ok(Keep)),
            (margin, Some(Ok(false)), Ok(Renew)),
            (margin - 1.0, Some(Ok(true)), Ok(Reconnect)),
            (0.0, Some(Err("clock")), Err("clock")),
            (f64::NAN, Some(Ok(false)), Ok(Renew)),
        ] {
            let mut deadline = answer;
            let result = provider.renewal(remaining, |name| {
                assert_eq!(name, field);
                deadline.take().expect("unexpected deadline read")
            });
            assert_eq!(result, expected);
            assert_eq!(deadline, None);
        }
    }
}

#[test]
fn renewal_failure_and_omitted_replacements_follow_provider_rules() {
    assert!(Instagram.keep_after_failure());
    assert!(!TikTok.keep_after_failure());
    for supplied in [false, true] {
        assert!(TikTok.replace("accessToken", supplied));
        assert_eq!(TikTok.replace("refreshToken", supplied), supplied);
        assert_eq!(TikTok.replace("scope", supplied), supplied);
        assert_eq!(Instagram.replace("accessToken", supplied), supplied);
    }
}

#[test]
fn expiry_converts_seconds_without_rounding_or_saturation() {
    assert_eq!(duration_ms(0.0005), 0.5);
    assert_eq!(duration_ms(-1.25), -1250.0);
    assert_eq!(duration_ms(f64::MAX), f64::INFINITY);
    assert!(duration_ms(f64::NAN).is_nan());
}
