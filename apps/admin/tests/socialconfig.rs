use superadmin::socialconfig::{Network, missing, ready};

#[test]
fn resolution_requires_every_field() {
    for mask in 0..16 {
        let flags = [1, 2, 4].map(|bit| mask & bit != 0);
        assert_eq!(ready(Some(flags), mask & 8 != 0), mask == 15);
    }
}

#[test]
fn diagnostics_inspect_only_a_present_key() {
    assert!(ready(None, true));
    assert!(!ready(None, false));
}

#[test]
fn diagnostics_keep_network_order_and_append_shared_problem_last() {
    for (network, names) in [
        (
            Network::TikTok,
            [
                "TIKTOK_CLIENT_KEY",
                "TIKTOK_CLIENT_SECRET",
                "TIKTOK_REDIRECT_URI",
            ],
        ),
        (
            Network::Instagram,
            [
                "INSTAGRAM_APP_ID",
                "INSTAGRAM_APP_SECRET",
                "INSTAGRAM_REDIRECT_URI",
            ],
        ),
    ] {
        assert_eq!(
            missing(network, [false; 3], false),
            [names[0], names[1], names[2], "SOCIAL_TOKEN_KEY"]
        );
    }
    assert_eq!(
        missing(Network::TikTok, [true, false, true], true),
        ["TIKTOK_CLIENT_SECRET"]
    );
    assert_eq!(
        missing(Network::Instagram, [true; 3], false),
        ["SOCIAL_TOKEN_KEY"]
    );
    assert!(missing(Network::Instagram, [true; 3], true).is_empty());
}
