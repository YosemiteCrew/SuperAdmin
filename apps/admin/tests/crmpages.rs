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

use serde_json::{Value, json};
use superadmin::crmpages::{CampaignLine, campaign_line, campaigns};

fn trace(tag: &str, props: Value, children: Vec<Value>) -> Value {
    json!({"tag":tag, "props":props, "children":children})
}

#[test]
fn the_overview_keeps_the_actions_connection_details_and_empty_history() {
    for mail in [true, false] {
        for chat in [true, false] {
            let page = campaigns(mail, chat, 0., "45", |tag, props, children| {
                assert_ne!(tag, "tbody");
                Ok::<_, ()>(trace(tag, props, children))
            })
            .unwrap();
            let panels = &page["children"];
            let controls = &panels[0]["children"][1]["children"];
            assert_eq!(controls[0]["tag"], "Sync");
            assert_eq!(controls[1]["props"]["href"], "/crm/compose");
            let status = &panels[1]["children"];
            for (index, state, detail) in [
                (0, if mail { "Configured" } else { "Not set" }, "Endpoint"),
                (1, if chat { "Connected" } else { "Not set" }, "Channel"),
            ] {
                let card = &status[index]["children"];
                assert_eq!(card[0]["children"][1]["props"]["children"], state);
                assert_eq!(card[1]["tag"], detail);
            }
            assert_eq!(
                status[1]["children"][1]["props"]["title"],
                if chat {
                    "Webhook active"
                } else {
                    "No webhook configured"
                }
            );
            let quick = &panels[2]["children"];
            assert_eq!(quick[0]["props"]["href"], "/crm/compose");
            assert_eq!(quick[1]["props"]["href"], "/crm/discord");
            let history = &panels[3]["children"];
            assert_eq!(history[1]["props"]["children"], "No campaigns sent yet.");
            assert_eq!(
                history[2]["props"]["children"],
                "Last 45 campaigns are kept. Plunk handles unsubscribe links and suppression."
            );
        }
    }
}

fn line(failures: Option<Value>) -> CampaignLine<Value> {
    CampaignLine {
        subject: json!("Café"),
        audience: json!("admins"),
        sent: json!(9),
        failures,
        when: json!("Yesterday"),
        sender: json!("example@example.invalid"),
    }
}

#[test]
fn a_history_uses_the_same_columns_and_only_shows_supplied_failures() {
    let mut titles = vec![];
    let mut bodies = 0;
    campaigns(false, true, 1., "50", |tag, props, _: Vec<()>| {
        if tag == "th" {
            titles.push(props["children"].as_str().unwrap().to_owned());
        }
        if tag == "tbody" {
            bodies += 1;
        }
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(titles, ["Subject", "Audience", "Sent", "Date", "By"]);
    assert_eq!(bodies, 1);
    for failure in [None, Some(json!(2))] {
        let row = campaign_line(line(failure.clone()), |tag, props, children| {
            Ok::<_, ()>(if tag == "Text" {
                props
            } else {
                trace(tag, props, children)
            })
        })
        .unwrap();
        assert_eq!(row["tag"], "tr");
        let cells = row["children"].as_array().unwrap();
        assert_eq!(cells.len(), 5);
        assert!(cells.iter().all(|cell| cell["tag"] == "td"));
        let values: Vec<_> = cells
            .iter()
            .map(|cell| cell["children"][0].clone())
            .collect();
        assert_eq!(
            values,
            json!(["Café", "admins", 9, "Yesterday", "example@example.invalid"])
                .as_array()
                .unwrap()
                .as_slice()
        );
        match failure {
            Some(number) => assert_eq!(
                cells[2]["children"][1]["children"],
                json!(["(", number, " failed)"])
            ),
            None => assert_eq!(cells[2]["children"], json!([9])),
        }
    }
}

#[test]
fn rendering_stops_at_the_first_failed_component() {
    for mode in [0, 1, 2, 3] {
        let run = |stop| {
            let mut visits = 0;
            let draw = |_: &str, _: Value, _: Vec<Value>| {
                visits += 1;
                if visits == stop {
                    Err(stop)
                } else {
                    Ok(Value::Null)
                }
            };
            let result = match mode {
                0 | 1 => campaigns(true, true, f64::from(mode), "50", draw),
                _ => campaign_line(line((mode == 3).then_some(json!(1))), draw),
            };
            (result, visits)
        };
        let (result, count) = run(0);
        assert_eq!(result, Ok(Value::Null));
        assert!(count > 5);
        for stop in 1..=count {
            assert_eq!(run(stop), (Err(stop), stop));
        }
    }
}
