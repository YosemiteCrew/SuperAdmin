use superadmin::reels::*;

#[test]
fn response_fields() {
    assert_eq!(PROFILE, [("user_id", "userId"), ("username", "username")]);
    assert_eq!(UPLOAD_TARGET, [("id", "containerId"), ("uri", "uploadUri")]);
    assert_eq!(
        CONTAINER_STATUS,
        [("status_code", "statusCode"), ("status", "error")]
    );
}

#[test]
fn finite_limits() {
    assert_eq!(publishing_limit(Some(-2.5), Some(0.0)), (-2.5, 0.0));
    assert_eq!(publishing_limit(Some(4.0), Some(99.5)), (4.0, 99.5));
    assert!(publishing_limit(Some(-0.0), None).0.is_sign_negative());
}

#[test]
fn independent_defaults() {
    for invalid in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
    ] {
        assert_eq!(publishing_limit(invalid, Some(7.0)), (0.0, 7.0));
        assert_eq!(publishing_limit(Some(3.0), invalid), (3.0, 50.0));
    }
}

#[test]
fn resumable_fields() {
    assert_eq!(
        creation_fields(None, "🎥", "false", |s| s),
        [
            ("media_type", "REELS"),
            ("upload_type", "resumable"),
            ("caption", "🎥"),
            ("share_to_feed", "false"),
        ]
    );
}

#[test]
fn url_fields() {
    for url in ["", "https://example.invalid/a?b=c&d=e"] {
        assert_eq!(
            creation_fields(Some(url), "a+b", "true", |s| s),
            [
                ("media_type", "REELS"),
                ("video_url", url),
                ("caption", "a+b"),
                ("share_to_feed", "true"),
            ]
        );
    }
}
