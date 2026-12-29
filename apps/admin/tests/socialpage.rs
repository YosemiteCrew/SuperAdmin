use superadmin::socialpage::{
    CALLBACK_ERRORS, Child, Disconnect, Network, callback_message, connected_message,
    instagram_card, load_step, page,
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

#[test]
fn only_known_connection_errors_have_a_display_message() {
    for &(key, message) in CALLBACK_ERRORS {
        assert_eq!(callback_message(key), Some(message));
    }
    for key in [
        "constructor",
        "__proto__",
        "toString",
        "",
        "access_denied ",
        "ACCESS_DENIED",
        "🐾",
    ] {
        assert_eq!(callback_message(key), None, "{key}");
    }
}

fn describe_panel(
    error: Option<String>,
    status: Option<String>,
    interrupt: Option<usize>,
    visited: &mut Vec<&'static str>,
) -> Result<String, usize> {
    page(
        error,
        status,
        "first".into(),
        "second".into(),
        |tag, attrs, children| {
            let i = visited.len();
            visited.push(tag);
            if interrupt == Some(i) {
                return Err(i);
            }
            let attr = |name| {
                attrs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, value)| *value)
                    .unwrap_or_default()
            };
            let body = children
                .into_iter()
                .map(|c| match c {
                    Child::Empty => "_".into(),
                    Child::Text(text) => text.into(),
                    Child::Element(value) => value,
                })
                .collect::<Vec<_>>()
                .join("|");
            if tag == "Link" {
                assert_eq!(attr("href"), "/audit");
                assert_eq!(attr("className"), "yc-auth-link-brand");
            }
            Ok(format!("<{tag}{}>{body}</{tag}>", attr("role")))
        },
    )
}

#[test]
fn both_notices_keep_the_card_positions_stable() {
    for error in [None, Some("problem".to_owned())] {
        for status in [None, Some("connected".to_owned())] {
            let mut visits = Vec::new();
            let html = describe_panel(error.clone(), status.clone(), None, &mut visits).unwrap();
            let alert = if error.is_some() {
                "<palert>problem</p>"
            } else {
                "_"
            };
            let success = if status.is_some() {
                "<pstatus>connected</p>"
            } else {
                "_"
            };
            let intro = "Post to the Yosemite Crew social accounts. Every post is recorded in the| |<Link>audit log</Link>|.";
            assert_eq!(
                html,
                format!(
                    "<div><header><h1>Social</h1>|<p>{intro}</p></header>|{alert}|{success}|first|second</div>"
                )
            );
            assert_eq!(
                visits.len(),
                5 + usize::from(error.is_some()) + usize::from(status.is_some())
            );
        }
    }
}

#[test]
fn rendering_propagates_each_failure_without_visiting_the_following_nodes() {
    let tags = ["h1", "Link", "p", "header", "p", "p", "div"];
    for index in 0..tags.len() {
        let mut visited = Vec::new();
        let result = describe_panel(
            Some("a".into()),
            Some("b".into()),
            Some(index),
            &mut visited,
        );
        assert_eq!(result, Err(index));
        assert_eq!(visited, &tags[..=index]);
    }
}
