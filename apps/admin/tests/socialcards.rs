use superadmin::socialcards::{
    Network::{Instagram, TikTok},
    lapsed, post, reel,
};

#[test]
fn reels_show_quota_only_when_available() {
    let card = reel(false, true);
    assert_eq!(card.fallback, Some("the Instagram account"));
    assert_eq!(card.title, "New Reel");
    assert_eq!(card.quota, Some(" posts used in the last 24 hours."));
    assert_eq!(reel(true, false).quota, None);
    assert_eq!(reel(true, true).fallback, None);
}

#[test]
fn lapse_keeps_account_label_and_reconnect_notice() {
    assert_eq!(lapsed(false).fallback, Some("the Instagram account"));
    assert_eq!(lapsed(true).fallback, None);
    assert_eq!(
        lapsed(true).notice,
        ". Nothing can be posted until it is connected again."
    );
}

#[test]
fn creator_presence_controls_warning_with_empty_defaults() {
    let card = post(false, false);
    assert_eq!(card.fallback, Some("the TikTok account"));
    assert!(card.warning.unwrap().contains("only inbox drafts"));
    assert_eq!(card.title, "New post");
    let available = post(true, true);
    assert_eq!(available.warning, None);
    assert_eq!(available.fallback, None);
    for plan in [card, available] {
        assert_eq!(
            serde_json::to_value(plan.audience).unwrap(),
            serde_json::json!([])
        );
        assert!(!plan.disabled);
    }
}

#[test]
fn disconnected_messages_distinguish_reels() {
    assert!(
        Instagram
            .disconnected()
            .contains("Instagram account to post Reels from here.")
    );
    assert!(
        TikTok
            .disconnected()
            .contains("TikTok account to post from here.")
    );
}

#[test]
fn setup_hints_stay_with_their_network() {
    let ig = Instagram.instructions();
    let tt = TikTok.instructions();
    assert_eq!(ig.emphasis, "API setup with Instagram login");
    assert!(ig.after.contains("not the Meta app id"));
    assert!(tt.prompt.contains("environment variables"));
    assert_eq!(tt.emphasis, "openssl rand -hex 32");
    assert!(tt.after.contains("forces a reconnect"));
}
