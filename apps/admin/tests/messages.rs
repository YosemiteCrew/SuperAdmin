use superadmin::messages::{
    SendPlan::*, broadcast, defaults, delivery, failure_prefix, settings, test,
};

#[test]
fn settings_accept_clear_and_valid_targets() {
    for checked in [true, false] {
        for (empty, valid) in [(true, false), (false, true)] {
            let plan = settings(empty, valid, checked).unwrap();
            assert_eq!(plan.notify_on_events, checked);
            assert_eq!(plan.revalidate, "/crm/discord");
        }
        assert_eq!(
            settings(false, false, checked).err(),
            Some("Enter a valid Discord webhook URL.")
        );
    }
}

#[test]
fn defaults_only_replace_ineligible_metadata() {
    assert!(defaults(true, true).is_none());
    for (target, events) in [(false, false), (false, true), (true, false)] {
        let config = defaults(target, events).unwrap();
        assert!(config.webhook_url.is_empty());
        assert!(config.channel_name.is_empty());
        assert!(!config.notify_on_events);
    }
}

#[test]
fn test_and_broadcast_have_distinct_errors() {
    assert_eq!(
        test(false),
        Reject {
            error: "Save a valid webhook URL first."
        }
    );
    assert_eq!(
        test(true),
        Send {
            fallback: "Webhook test failed."
        }
    );
    for n in [0.0, 1.0] {
        assert_eq!(
            broadcast(n),
            Reject {
                error: "Message cannot be empty."
            }
        );
    }
    assert_eq!(
        broadcast(2.0),
        Send {
            fallback: "Failed to send message."
        }
    );
}

#[test]
fn explicit_and_automatic_delivery_differ() {
    for enabled in [true, false] {
        assert_eq!(
            delivery(false, false, enabled),
            Err("Discord webhook URL is not configured.")
        );
        assert_eq!(delivery(true, false, enabled), Ok(true));
        assert_eq!(delivery(false, true, enabled), Ok(false));
        assert_eq!(delivery(true, true, enabled), Ok(enabled));
    }
    assert_eq!(failure_prefix(true), None);
    assert_eq!(failure_prefix(false), Some("Discord webhook failed"));
}
