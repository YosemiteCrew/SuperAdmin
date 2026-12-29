use superadmin::settings::{self, Outcome, clear_session, provider_outcome};

const COOKIES: [&str; 5] = [
    "sAccessToken",
    "sRefreshToken",
    "sFrontToken",
    "sAntiCsrf",
    "st-last-access-token-update",
];

#[test]
fn clears_in_order_before_returning_the_destination() {
    let mut removed = Vec::new();
    let destination = clear_session(|name| {
        removed.push(name);
        Ok::<_, ()>(())
    });
    assert_eq!(removed, COOKIES);
    assert_eq!(destination, Ok("/auth"));
}

#[test]
fn a_failed_removal_stops_at_that_cookie() {
    for (index, &blocked) in COOKIES.iter().enumerate() {
        let mut seen = Vec::new();
        let result = clear_session(|name| {
            seen.push(name);
            if name == blocked { Err(name) } else { Ok(()) }
        });
        assert_eq!(seen, COOKIES[..=index]);
        assert_eq!(result, Err(blocked));
    }
}

#[test]
fn address_rejections_have_distinct_messages() {
    assert_eq!(settings::RECIPE, "emailpassword");
    assert_eq!(Outcome::Invalid.message(), "Enter a valid email address.");
    assert_eq!(
        Outcome::NoLogin.message(),
        "This account has no email/password login to update."
    );
    assert_eq!(
        Outcome::Unchanged.message(),
        "That is already your email address."
    );
}

#[test]
fn provider_responses_stop_at_the_first_matching_status() {
    let statuses = [
        "EMAIL_ALREADY_EXISTS_ERROR",
        "EMAIL_CHANGE_NOT_ALLOWED_ERROR",
        "OK",
    ];
    for (status, count, expected, message) in [
        (
            statuses[0],
            1,
            Outcome::InUse,
            "That email is already in use by another account.",
        ),
        (
            statuses[1],
            2,
            Outcome::NotAllowed,
            "Email change is not allowed for this account.",
        ),
        (
            statuses[2],
            3,
            Outcome::Updated,
            "Email updated. Please verify your new address.",
        ),
        (
            "ok",
            3,
            Outcome::Failed,
            "Could not update your email. Please try again.",
        ),
    ] {
        let mut seen = Vec::new();
        let result = provider_outcome(|candidate| {
            seen.push(candidate);
            Ok::<_, ()>(candidate == status)
        });
        assert_eq!(result, Ok(expected));
        assert_eq!(seen, statuses[..count]);
        assert_eq!(expected.message(), message);
    }
    assert_eq!(settings::ACTION, "user.email_change");
    assert_eq!(settings::SETTINGS, "/settings");
}

#[test]
fn status_read_failures_propagate_immediately() {
    for fail in 1..=3 {
        let mut reads = 0;
        let result = provider_outcome(|_| {
            reads += 1;
            if reads == fail { Err(reads) } else { Ok(false) }
        });
        assert_eq!(result, Err(fail));
        assert_eq!(reads, fail);
    }
}
