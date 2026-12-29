use serde_json::json;
use superadmin::social::{known_privacy, post, reel, video_failure};

#[test]
fn upload_limits_keep_the_first_error_and_accept_the_exact_byte_limit() {
    let check = |size, kind| video_failure(Some((size, kind)));
    assert_eq!(
        video_failure(None),
        Some(json!({"status":400,"message":"A video file is required"}))
    );
    assert_eq!(
        check(0.0, "text/plain"),
        Some(json!({"status":400,"message":"The video file is empty"}))
    );
    assert_eq!(
        check(67_108_865.0, "text/plain"),
        Some(json!({"status":413,"message":"The video exceeds the 64MB limit"}))
    );
    assert_eq!(
        check(1.0, "video/webm"),
        Some(json!({"status":400,"message":"Only MP4 video is accepted"}))
    );
    assert_eq!(check(67_108_864.0, "video/mp4"), None);
    assert_eq!(check(1.0, ""), None);
}

#[test]
fn only_explicit_direct_posts_use_a_profile() {
    for mode in ["DIRECT", "draft", "", " direct"] {
        let options = post(mode, "\u{feff} ", "invalid", ["true", "1", "TRUE"]).unwrap();
        assert_eq!(
            options,
            json!({
                "mode":"draft", "options":{"title":"","privacy":"SELF_ONLY","coverMs":1000,
                    "disableComment":true,"disableDuet":false,"disableStitch":false}
            })
        );
    }
    for privacy in [
        "PUBLIC_TO_EVERYONE",
        "MUTUAL_FOLLOW_FRIENDS",
        "FOLLOWER_OF_CREATOR",
        "SELF_ONLY",
    ] {
        assert!(known_privacy(privacy));
        let body = post("direct", "  Clip \n", privacy, ["false", "true", "true"]).unwrap();
        assert_eq!(
            body,
            json!({
                "mode":"direct","options":{"title":"Clip","privacy":privacy,"coverMs":1000,
                "disableComment":false,"disableDuet":true,"disableStitch":true}
            })
        );
        assert_eq!(
            post("draft", "", privacy, [""; 3]).unwrap()["options"]["privacy"],
            privacy
        );
    }
    assert!(!known_privacy("self_only"));
    assert_eq!(
        post("direct", "  ", "", [""; 3]).unwrap_err()["message"],
        "A caption is required"
    );
    assert_eq!(
        post("direct", "clip", "", [""; 3]).unwrap_err()["message"],
        "A valid privacy level is required"
    );
}

#[test]
fn both_forms_count_utf16_after_trimming_before_other_errors() {
    let exact = "🐶".repeat(1100);
    let at_limit = format!("\u{feff}{exact} ");
    assert_eq!(
        post("direct", &at_limit, "SELF_ONLY", [""; 3]).unwrap()["options"]["title"],
        exact
    );
    assert_eq!(
        reel(&at_limit, "", "  ", |_| panic!()).unwrap(),
        json!({"options":{"caption":exact,"shareToFeed":true}})
    );
    let long = exact + "x";
    let error = json!({"status":400,"message":"The caption exceeds 2200 characters"});
    assert_eq!(post("direct", &long, "", [""; 3]), Err(error.clone()));
    assert_eq!(post("draft", &long, "", [""; 3]), Err(error.clone()));
    assert_eq!(reel(&long, "", "bad", |_| panic!()), Err(error));
}

#[test]
fn reels_prefer_normalized_secure_links_and_only_explicitly_hide_the_feed() {
    assert_eq!(
        reel("", "false", "  https://EXAMPLE.test  ", |raw| {
            assert_eq!(raw, "https://EXAMPLE.test");
            Some(("https:".into(), "https://example.test/".into()))
        })
        .unwrap(),
        json!({"videoUrl":"https://example.test/","options":{"caption":"","shareToFeed":false}})
    );
    assert_eq!(
        reel("", "False", "", |_| panic!()).unwrap()["options"]["shareToFeed"],
        true
    );
    assert_eq!(
        reel("", "", "bad", |_| None).unwrap_err()["message"],
        "videoUrl must be a valid URL"
    );
    assert_eq!(
        reel("", "", "http://example.test", |url| Some((
            "http:".into(),
            url.into()
        )))
        .unwrap_err()["message"],
        "videoUrl must be an https URL"
    );
}
