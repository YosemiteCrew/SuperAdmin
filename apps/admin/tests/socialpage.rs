use superadmin::socialpage::{
    CALLBACK_ERRORS, Disconnect, Network, connected_message, instagram_card, load_step,
};

#[test]
fn setup_and_connection_absence_have_distinct_cards() {
    assert_eq!(load_step(true, false), "unconfigured");
    assert_eq!(load_step(true, true), "read");
    assert_eq!(load_step(false, false), "disconnected");
    assert_eq!(load_step(false, true), "connected");
}

#[test]
fn expiry_is_inclusive_and_unordered_values_do_not_lapse() {
    assert_eq!(instagram_card(9.0, 10.0), "lapsed");
    assert_eq!(instagram_card(10.0, 10.0), "lapsed");
    assert_eq!(instagram_card(11.0, 10.0), "connected");
    assert_eq!(instagram_card(f64::NAN, 10.0), "connected");
}

#[test]
fn callback_copy_keeps_network_fallback_and_cancellation() {
    assert_eq!(connected_message(true), "Instagram connected.");
    assert_eq!(connected_message(false), "TikTok connected.");
    assert_eq!(CALLBACK_ERRORS.len(), 6);
    assert!(CALLBACK_ERRORS.contains(&("access_denied", "The connection was cancelled.")));
}

#[test]
fn absent_configuration_stops_before_reading() {
    assert_eq!(Disconnect::start(true), None);
    let blocked = Disconnect::start(false).unwrap();
    assert!(!blocked.audit());
    assert_eq!(
        blocked.message(Network::TikTok),
        "TikTok posting is not configured on this host."
    );
    assert_eq!(
        blocked.message(Network::Instagram),
        "Instagram posting is not configured on this host."
    );
}

#[test]
fn only_cleared_material_triggers_an_audit() {
    let absent = Disconnect::finish(false);
    let cleared = Disconnect::finish(true);
    assert!(!absent.audit());
    assert!(cleared.audit());
    for (network, slug, label) in [
        (Network::TikTok, "tiktok", "TikTok"),
        (Network::Instagram, "instagram", "Instagram"),
    ] {
        assert_eq!(network.slug(), slug);
        assert_eq!(
            absent.message(network),
            format!("{label} is not connected.")
        );
        assert_eq!(
            cleared.message(network),
            format!("{label} has been disconnected.")
        );
    }
}
