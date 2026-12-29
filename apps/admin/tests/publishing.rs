use superadmin::publishing::{
    Field::{self, Bool, Input, Text},
    Response, failure, instagram_outcome, outcome,
};

fn check(response: Response, status: u16, fields: &[(&str, Field)]) {
    assert_eq!(response.status, status);
    assert_eq!(response.fields, fields);
}

#[test]
fn post_outcomes() {
    check(
        outcome(true, "not_connected"),
        200,
        &[("publishId", Input("publishId")), ("mode", Input("mode"))],
    );
    check(
        outcome(false, "not_connected"),
        409,
        &[("error", Text("TikTok is not connected"))],
    );
    for reason in ["privacy_rejected", "unknown", ""] {
        check(
            outcome(false, reason),
            422,
            &[
                (
                    "error",
                    Text("This account cannot post at that privacy level right now"),
                ),
                ("allowed", Input("allowed")),
            ],
        );
    }
}

fn reel(ok: bool, tag: &str) -> Response {
    instagram_outcome(ok, || Ok::<_, ()>(tag.to_owned())).unwrap()
}

#[test]
fn stops_reading_a_reel_at_the_first_matching_condition() {
    for (ok, tags, expected) in [
        (true, vec!["published"], 200),
        (true, vec!["processing", "already_published"], 200),
        (false, vec!["not_connected"], 409),
        (false, vec!["unknown", "container_expired"], 410),
    ] {
        let mut reads = tags.into_iter();
        let response = instagram_outcome(ok, || reads.next().map(String::from).ok_or("extra read"));
        assert_eq!(response.unwrap().status, expected);
        assert!(reads.next().is_none());
    }
    let mut reads = [Ok(String::from("unknown")), Err("stop")].into_iter();
    assert_eq!(
        instagram_outcome(false, || reads.next().unwrap()),
        Err("stop")
    );
}

#[test]
fn reel_states() {
    check(
        reel(true, "published"),
        200,
        &[("state", Text("published")), ("mediaId", Input("mediaId"))],
    );
    check(
        reel(true, "already_published"),
        200,
        &[
            ("state", Text("published")),
            ("alreadyPublished", Bool(true)),
        ],
    );
    for state in ["processing", "unknown", "not_connected", ""] {
        check(
            reel(true, state),
            202,
            &[
                ("state", Text("processing")),
                ("containerId", Input("containerId")),
            ],
        );
    }
}

#[test]
fn reel_rejections() {
    check(
        reel(false, "not_connected"),
        409,
        &[("error", Text("Instagram is not connected"))],
    );
    check(
        reel(false, "container_expired"),
        410,
        &[(
            "error",
            Text(
                "The Instagram container expired before it could be published. Create the post again.",
            ),
        )],
    );
    for reason in ["container_failed", "published", "unknown", ""] {
        check(
            reel(false, reason),
            502,
            &[
                ("error", Text("Instagram could not process the video")),
                ("detail", Input("detail")),
            ],
        );
    }
}

#[test]
fn upstream_errors() {
    check(
        failure(true),
        502,
        &[("error", Input("message")), ("code", Input("code"))],
    );
    check(failure(false), 500, &[("error", Text("Publishing failed"))]);
}
