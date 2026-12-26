use superadmin::signout::{Effect, Origin, respond, same_origin};

#[test]
fn absent_origin_skips_both_reads() {
    assert!(same_origin(false, |_| -> Result<String, ()> {
        panic!("unexpected origin lookup")
    }));
}

#[test]
fn compares_resolved_origins_in_order() {
    for (public, expected) in [(0xd800, true), (0xd801, false), (0xfffd, false)] {
        let mut calls = vec![];
        let allowed = same_origin(true, |source| {
            calls.push(source);
            Ok::<_, ()>(vec![match source {
                Origin::Request => 0xd800_u16,
                Origin::Public => public,
            }])
        });
        assert_eq!(allowed, expected);
        assert_eq!(calls, [Origin::Request, Origin::Public]);
    }
}

#[test]
fn malformed_origins_stop_at_failure() {
    for (bad, count) in [(Origin::Request, 1), (Origin::Public, 2)] {
        let mut reads = 0;
        assert!(!same_origin(true, |source| {
            reads += 1;
            if source == bad { Err(()) } else { Ok("null") }
        }));
        assert_eq!(reads, count);
    }
}

fn effects(allowed: bool, production: bool) -> Vec<Effect> {
    let mut trace = vec![];
    respond(allowed, production, |effect| {
        trace.push(effect);
        Ok::<_, ()>(())
    })
    .unwrap();
    trace
}

#[test]
fn denied_has_only_json_error() {
    for production in [false, true] {
        assert_eq!(
            effects(false, production),
            [Effect::Deny(403, "Cross-origin request refused")]
        );
    }
}

#[test]
fn redirect_then_exact_ordered_headers() {
    let cookies = [
        "sAccessToken=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly; SameSite=Lax",
        "sRefreshToken=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/api/auth/session/refresh; HttpOnly; SameSite=Lax",
        "sFrontToken=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly; SameSite=Lax",
        "sAntiCsrf=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/api/auth; HttpOnly; SameSite=Lax",
        "st-last-access-token-update=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly; SameSite=Lax",
    ];
    for (production, suffix) in [(false, ""), (true, "; Secure")] {
        let mut expected = vec![Effect::RedirectToAuth];
        expected
            .extend(cookies.map(|value| Effect::Append("Set-Cookie", format!("{value}{suffix}"))));
        assert_eq!(effects(true, production), expected);
    }
}

#[test]
fn callback_errors_stop_the_response() {
    for allowed in [true, false] {
        let full = effects(allowed, true);
        for at in 1..=full.len() {
            let mut trace = vec![];
            let result = respond(allowed, true, |effect| {
                trace.push(effect);
                if trace.len() == at { Err(at) } else { Ok(()) }
            });
            assert_eq!(result, Err(at));
            assert_eq!(trace, full[..at]);
        }
    }
}
