use superadmin::crmpages::{card, empty_message, initials, overview, queue, show_failures};

#[test]
fn independent_connections_keep_their_details() {
    for plunk in [false, true] {
        for discord in [false, true] {
            let view = overview(plunk, discord);
            assert_eq!(view.plunk.connected, plunk);
            assert_eq!(view.discord.connected, discord);
            assert_eq!(view.plunk.connected_label, "Configured");
            assert_eq!(view.discord.connected_label, "Connected");
            assert_eq!(
                view.discord_fallback,
                if discord {
                    "Webhook active"
                } else {
                    "No webhook configured"
                }
            );
            assert_eq!(view.compose.href, "/crm/compose");
            assert_eq!(view.configure.href, "/crm/discord");
        }
    }
}

#[test]
fn only_positive_failures_are_shown() {
    for count in [0.0, -1.0, f64::NAN] {
        assert!(!show_failures(count));
    }
    assert!(show_failures(1.0));
}

#[test]
fn empty_lists_have_distinct_messages() {
    assert_eq!(
        empty_message("campaigns", 0.0),
        Some("No campaigns sent yet.")
    );
    assert_eq!(
        empty_message("requests", 0.0),
        Some("No contact requests here yet.")
    );
    assert_eq!(empty_message("requests", 1.0), None);
    assert_eq!(empty_message("campaigns", 1.0), None);
}

#[test]
fn spam_follows_all_and_only_all_omits_the_page_filter() {
    let keys = ["new", "in_progress", "closed", "spam"].map(String::from);
    for key in ["new", "in_progress", "closed", "all", "spam"] {
        let q = queue(&keys, Some(key));
        assert_eq!(
            q.tabs.iter().map(|t| t.key).collect::<Vec<_>>(),
            ["new", "in_progress", "closed", "all", "spam"]
        );
        assert_eq!(
            q.tabs
                .iter()
                .filter(|t| t.active)
                .map(|t| t.key)
                .collect::<Vec<_>>(),
            [key]
        );
        assert_eq!(q.tabs[0].href, "/crm/requests");
        assert_eq!(q.tabs[3].href, "/crm/requests?status=all");
        assert_eq!(q.tabs[4].href, "/crm/requests?status=spam");
        if key == "all" {
            assert_eq!(q.status, None);
            assert_eq!(q.next_prefix, "/crm/requests?cursor=");
        } else {
            assert_eq!(q.status, Some(key));
            assert_eq!(q.next_prefix, format!("/crm/requests?status={key}&cursor="));
        }
    }
}

#[test]
fn unknown_filters_default_to_new() {
    let keys = ["new", "closed"].map(String::from);
    for input in [None, Some(""), Some("ALL"), Some("spam "), Some("新")] {
        assert_eq!(queue(&keys, input).status, Some("new"));
    }
}

#[test]
fn initials_preserve_prefix_and_first_two_word_offsets() {
    assert!(initials("").is_empty());
    assert_eq!(initials("x"), [0]);
    assert_eq!(initials("..xx"), [0, 1]);
    assert_eq!(initials(".__"), [0, 1]);
    assert_eq!(initials("-xx. _\t-x x"), [1, 8]);
    assert_eq!(initials("xx\u{feff}x"), [0, 3]);
}

#[test]
fn avatar_wraps_before_selecting_a_color() {
    assert_eq!(card(&[254, 1], 7).color, 0);
    assert_eq!(card(&[254, 2], 7).color, 1);
    assert_eq!(card(&[1, u32::MAX], 7).color, 1);
    assert_eq!(card(&[0x1f600], 0).color, 0);
}

#[test]
fn card_uses_code_points_and_rotates_after_modulo() {
    let row = card(&[0x1f600, 0xd800, 65], 7);
    assert_eq!(row.color, ((0x1f600 + 0xd800 + 65) % 255) % 7);
    assert_eq!(row.account_prefix, "/users/");
    assert_eq!(row.prospect, "Prospect (no account yet)");
    assert_eq!(row.subscribed, "Newsletter opt-in");
    assert_eq!(row.unsubscribed, "No newsletter consent");
    assert_eq!(card(&[], 3).color, 0);
}
