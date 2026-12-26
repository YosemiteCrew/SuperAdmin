use superadmin::scheduled::{ACTOR, Check, Provider, Rejection, prepare};

#[test]
fn disabled_and_rejected_requests_stop_before_configuration() {
    for (enabled, expected, calls) in [
        (false, (503, "Scheduled posting is not enabled"), vec![]),
        (
            true,
            (401, "Unauthorized"),
            vec![Check::Verify("x-scheduler-key")],
        ),
    ] {
        let mut seen = Vec::new();
        let result = prepare(Provider::TikTok, enabled, |step| {
            seen.push(step);
            Ok::<_, ()>(false)
        });
        assert_eq!(result.unwrap().unwrap().response(), expected);
        assert_eq!(seen, calls);
    }
}

#[test]
fn configuration_and_body_errors_keep_their_responses() {
    for (provider, message) in [
        (Provider::Instagram, "Instagram posting is not configured"),
        (Provider::TikTok, "TikTok posting is not configured"),
    ] {
        let error = prepare(provider, true, |step| Ok::<_, ()>(step != Check::Configure));
        assert_eq!(error.unwrap().unwrap().response(), (503, message));
    }
    assert_eq!(
        Rejection::Multipart.response(),
        (400, "Expected a multipart form body")
    );
}

#[test]
fn callback_failures_stop_at_the_failing_step() {
    for fail in 1..=2 {
        let mut count = 0;
        let result = prepare(Provider::Instagram, true, |_| {
            count += 1;
            if count == fail { Err(count) } else { Ok(true) }
        });
        assert_eq!(result, Err(fail));
        assert_eq!(count, fail);
    }
}

#[test]
fn ready_posts_preserve_actor_and_upload_fields() {
    for (provider, fields) in [
        (Provider::Instagram, vec!["options"]),
        (Provider::TikTok, vec!["mode", "options"]),
    ] {
        let mut seen = Vec::new();
        let result = prepare(provider, true, |step| {
            seen.push(step);
            Ok::<_, ()>(true)
        });
        assert_eq!(result, Ok(None));
        assert_eq!(seen, [Check::Verify("x-scheduler-key"), Check::Configure]);
        assert_eq!(provider.upload_fields(), fields);
    }
    assert_eq!(ACTOR, "scheduler:social-poster");
}

#[test]
fn both_providers_enforce_the_same_checks_and_propagate_the_original_error() {
    let verify = Check::Verify("x-scheduler-key");
    let configure = Check::Configure;
    for provider in [Provider::Instagram, Provider::TikTok] {
        for (enabled, steps, expected) in [
            (false, vec![], Ok(Some(Rejection::Disabled))),
            (
                true,
                vec![(&verify, Ok(false))],
                Ok(Some(Rejection::Unauthorized)),
            ),
            (
                true,
                vec![(&verify, Err("verification failed"))],
                Err("verification failed"),
            ),
            (
                true,
                vec![(&verify, Ok(true)), (&configure, Ok(false))],
                Ok(Some(Rejection::Unconfigured(provider))),
            ),
            (
                true,
                vec![
                    (&verify, Ok(true)),
                    (&configure, Err("configuration failed")),
                ],
                Err("configuration failed"),
            ),
            (
                true,
                vec![(&verify, Ok(true)), (&configure, Ok(true))],
                Ok(None),
            ),
        ] {
            let mut remaining = steps.into_iter();
            let result = prepare(provider, enabled, |step| {
                let (required, outcome) = remaining.next().expect("unexpected scheduler check");
                assert_eq!(&step, required);
                outcome
            });
            assert_eq!(result, expected, "{provider:?}");
            assert_eq!(remaining.next(), None, "skipped a check for {provider:?}");
        }
    }
}
