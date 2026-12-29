use superadmin::scheduled::{
    ACTOR, Check, ManualRequest, Provider, Rejection, prepare, prepare_manual,
};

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

fn configure_manual(
    request: ManualRequest,
    expected: Option<Result<bool, &'static str>>,
) -> Result<Option<Rejection>, &'static str> {
    let mut remaining = expected;
    let result = prepare_manual(request, || {
        remaining.take().expect("unexpected configuration")
    });
    assert_eq!(remaining, None, "configuration was skipped");
    result
}

#[test]
fn manual_posts_refuse_cross_origin_and_require_the_selected_configuration() {
    use superadmin::scheduled::manual_origin;
    assert_eq!(
        manual_origin(false).unwrap().response(),
        (403, "Cross-origin request refused")
    );
    assert_eq!(manual_origin(true), None);
    for provider in [Provider::Instagram, Provider::TikTok] {
        let post = || ManualRequest::Post(provider);
        assert_eq!(
            configure_manual(post(), Some(Ok(false))),
            Ok(Some(Rejection::Unconfigured(provider)))
        );
        assert_eq!(configure_manual(post(), Some(Ok(true))), Ok(None));
        assert_eq!(configure_manual(post(), Some(Err("config"))), Err("config"));
    }
}

#[test]
fn status_requires_an_id_before_configuration_and_a_usable_connection() {
    use superadmin::scheduled::manual_connection;
    let status = |publish_id_length| ManualRequest::Status { publish_id_length };
    let missing = configure_manual(status(0), None).unwrap().unwrap();
    assert_eq!(missing.response(), (400, "publishId is required"));
    assert_eq!(
        configure_manual(status(1), Some(Ok(false))),
        Ok(Some(Rejection::Unconfigured(Provider::TikTok)))
    );
    assert_eq!(configure_manual(status(2), Some(Ok(true))), Ok(None));
    assert_eq!(
        manual_connection(false).unwrap().response(),
        (409, "TikTok is not connected")
    );
    assert_eq!(manual_connection(true), None);
    assert_eq!(
        configure_manual(status(1), Some(Err("status config"))),
        Err("status config")
    );
}

#[test]
fn finish_distinguishes_malformed_json_from_a_missing_or_blank_container() {
    use superadmin::scheduled::manual_finish;
    assert_eq!(
        manual_finish(None).unwrap().response(),
        (400, "Invalid JSON body")
    );
    assert_eq!(
        manual_finish(Some(0)).unwrap().response(),
        (400, "containerId is required")
    );
    assert_eq!(manual_finish(Some(1)), None);
    assert_eq!(manual_finish(Some(3)), None);
}
