use superadmin::publicintake::{
    Body,
    Check::{Configured, Matches},
    Gate, Plan, Reply, consent, contact, finish, gate, invalid_json, retry_seconds,
};

#[test]
fn refusal_precedes_later_checks_and_success_requires_both() {
    for (allowed, configured, matches, result, order) in [
        (
            false,
            false,
            false,
            Gate::Limited {
                status: 429,
                message: "Too many requests",
            },
            &[][..],
        ),
        (
            true,
            false,
            true,
            Gate::Unconfigured { status: 503 },
            &[Configured],
        ),
        (
            true,
            true,
            false,
            Gate::Unauthorized {
                status: 401,
                message: "Unauthorized",
            },
            &[Configured, Matches],
        ),
        (true, true, true, Gate::Read, &[Configured, Matches]),
    ] {
        let mut seen = Vec::new();
        assert_eq!(
            gate(allowed, |check| {
                let answer = match check {
                    Configured => configured,
                    Matches => matches,
                };
                seen.push(check);
                Ok::<_, ()>(answer)
            }),
            Ok(result)
        );
        assert_eq!(seen, order);
    }
    for failure in [Configured, Matches] {
        assert_eq!(
            gate(true, |check| if check == failure {
                Err("failed")
            } else {
                Ok(true)
            }),
            Err("failed")
        );
    }
}

#[test]
fn retry_rounds_up_in_seconds_without_clamping() {
    for (ms, seconds) in [
        (-1001., -1.),
        (-1., 0.),
        (0., 0.),
        (1., 1.),
        (1000., 1.),
        (1001., 2.),
    ] {
        assert_eq!(retry_seconds(ms), seconds);
    }
    assert!(retry_seconds(f64::NAN).is_nan());
}

fn rejection(status: u16, message: &'static str) -> Reply {
    Reply {
        status,
        body: Body::Error { message },
    }
}

const OK: Reply = Reply {
    status: 200,
    body: Body::Success { ok: true },
};

#[test]
fn contact_discards_traps_even_if_other_fields_are_valid() {
    for valid in [false, true] {
        assert_eq!(contact(true, valid), Plan::Respond { reply: OK });
    }
    assert_eq!(
        contact(false, false),
        Plan::Respond {
            reply: rejection(400, "A valid email and message are required")
        }
    );
    assert_eq!(contact(false, true), Plan::Record);
}

#[test]
fn consent_appends_each_valid_decision_and_rejects_invalid_input() {
    assert_eq!(consent(true), Plan::Append);
    assert_eq!(
        consent(false),
        Plan::Respond {
            reply: rejection(
                400,
                "A consentId, a valid source, and at least one category decision are required"
            )
        }
    );
}

#[test]
fn malformed_json_and_conflicts_have_distinct_public_errors() {
    assert_eq!(invalid_json(), rejection(400, "Invalid JSON body"));
    assert_eq!(
        finish(true),
        rejection(
            409,
            "This submission id is already recorded with different content"
        )
    );
    assert_eq!(finish(false), OK);
}
