use superadmin::dashboard::*;

#[test]
fn requests_production_sample_and_limits_rows() {
    let plan = fetch();
    assert_eq!(plan.tenant_id, "public");
    assert_eq!((plan.limit, plan.recent, plan.audit), (100, 5, 8));
    assert!(!plan.demo);
    assert_eq!(plan.missing_email, "—");
}

#[test]
fn queue_distinguishes_missing_clear_and_pending() {
    for (count, value, hint) in [
        (None, "—", "Could not reach the platform backend"),
        (Some(0), "0", "Queue is clear"),
        (Some(3), "3", "Review queue →"),
    ] {
        let stat = approvals(count);
        assert_eq!((stat.value.as_str(), stat.hint), (value, hint));
    }
}

#[test]
fn rolling_window_is_inclusive_and_only_caps_full_samples() {
    let now = 604_800_000.0;
    let sample = signups(now, &[-1.0, 0.0, now + 1.0, f64::NAN], 4, 4);
    assert_eq!(sample.value, "2");
    assert_eq!(sample.label, "New in last 7 days");
    assert!(!sample.empty);
    assert!(signups(now, &[], 0, 0).empty);
    for (n, expected) in [(99, "99"), (100, "100+"), (101, "101")] {
        let result = signups(now, &vec![0.0; n], n, 5);
        assert_eq!(result.value, expected);
    }
    assert_eq!(sample_hint(99), None);
    assert_eq!(
        sample_hint(100).as_deref(),
        Some("Sampled from the 100 newest users")
    );
    assert_eq!(sample_hint(101), None);
    let mut times = [0.0; 100];
    times[0] = -1.0;
    assert_eq!(signups(now, &times, 100, 5).value, "99");
    let mut over = [0.0; 101];
    over[100] = -1.0;
    assert_eq!(signups(now, &over, 101, 5).value, "100");
}

#[test]
fn latest_distinguishes_missing_and_falsy_dates() {
    assert!(!latest(None).hint);
    for ms in [0.0, -0.0, f64::NAN] {
        let result = latest(Some(ms));
        assert!(result.hint);
        assert!(!result.relative);
        assert_eq!(result.placeholder, "—");
    }
    assert!(latest(Some(-1.0)).relative);
}

#[test]
fn signup_age_is_relative_to_the_actual_join_time() {
    let joined = 1_730_123_456_789.0;
    assert_eq!(relative(joined - 1.0, joined).as_deref(), Some("just now"));
    assert_eq!(
        relative(joined + 60_000.0, joined).as_deref(),
        Some("1 min ago")
    );
    assert_eq!(
        relative(joined + 3_600_000.0, joined).as_deref(),
        Some("1 hr ago")
    );
    assert_eq!(relative(joined + 604_800_000.0, joined), None);
}

#[test]
fn relative_uses_whole_units_then_locale() {
    for (elapsed, label) in [
        (-1.0, "just now"),
        (59_999.0, "just now"),
        (60_000.0, "1 min ago"),
        (3_599_999.0, "59 min ago"),
        (3_600_000.0, "1 hr ago"),
        (86_399_999.0, "23 hr ago"),
        (86_400_000.0, "1 day ago"),
        (604_799_999.0, "6 days ago"),
    ] {
        assert_eq!(relative(elapsed, 0.0).as_deref(), Some(label));
    }
    for elapsed in [604_800_000.0, f64::INFINITY, f64::NAN] {
        assert_eq!(relative(elapsed, 0.0), None);
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn initials_use_ascii_local_parts() {
    for (input, expected) in [
        ("", "?"),
        ("a", "A"),
        ("ab", "AB"),
        ("aB.7-z@xy", "A7"),
        ("éK_9!!z", "9Z"),
        ("@xy", "?"),
    ] {
        assert_eq!(initials(&units(input)), expected);
    }
    assert_eq!(initials(&[97, 0xd800, 98]), "AB");
}

#[test]
fn tones_wrap_by_code_unit() {
    assert_eq!(tone(&[0xd800]), 0);
    assert_eq!(tone(&[0xd801]), 1);
    assert_eq!(tone(&units("🚀abcXYZ123456")), 0);
}

#[test]
fn methods_keep_first_index_of_each_exact_id() {
    let ids = [
        units("a"),
        units("A"),
        units("a"),
        vec![0xd800],
        vec![0xd801],
        vec![0xd800],
    ];
    assert_eq!(methods(&ids), [0, 1, 3, 4]);
    assert!(methods(&[]).is_empty());
}

use serde_json::{Value, json};

fn element(tag: &str, props: Value, rows: Vec<Value>) -> Result<Value, &'static str> {
    Ok(json!({"tag":tag, "props":props, "rows":rows}))
}

fn text(card: &Value) -> Vec<&str> {
    card["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            assert_eq!(line["tag"], "p");
            line["props"]["children"].as_str().unwrap()
        })
        .collect()
}

fn summary() -> Overview {
    Overview {
        total: "200".into(),
        signups: signups(0., &[0.; 100], 100, 5),
        sample: sample_hint(100),
        latest: Reading {
            value: "just now".into(),
            sub: None,
            hint: Some("Jan 1, 2026".into()),
        },
        approvals: Reading {
            value: "3".into(),
            sub: None,
            hint: Some("Review queue →".into()),
        },
    }
}

#[test]
fn signup_notes_and_the_approval_destination_stay_with_their_counts() {
    let page = overview(summary(), json!("panels"), element).unwrap();
    let rows = &page["rows"];
    assert_eq!(rows[0]["tag"], "header");
    assert_eq!(rows[0]["rows"][0]["props"]["children"], "Dashboard");
    assert_eq!(
        rows[0]["rows"][1]["props"]["children"],
        "Overview of activity in your Super Admin account."
    );
    assert_eq!(
        rows[1]["props"]["className"],
        "grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4"
    );
    let cards = &rows[1]["rows"];
    assert_eq!(text(&cards[0]), ["Total users", "200"]);
    assert_eq!(
        text(&cards[1]),
        [
            "New in last 7 days",
            "100+",
            "Sampled from the 100 newest users"
        ]
    );
    assert_eq!(
        text(&cards[2]),
        ["Latest signup", "just now", "Jan 1, 2026"]
    );
    assert_eq!(cards[3]["tag"], "Link");
    assert_eq!(
        cards[3]["props"],
        json!({"href":"/approvals","className":"group"})
    );
    assert_eq!(
        text(&cards[3]["rows"][0]),
        ["Businesses awaiting approval", "3", "Review queue →"]
    );
    assert_eq!(rows[2], "panels");
}

fn rates() -> Growth {
    Growth {
        total: "620".into(),
        week: "7".into(),
        month: "33".into(),
        sample: Some("sample".into()),
        verification: Reading {
            value: "25%".into(),
            sub: Some("2 of 8".into()),
            hint: None,
        },
        mfa: Reading {
            value: "50%".into(),
            sub: Some("3 of 6".into()),
            hint: Some("refreshed".into()),
        },
    }
}

#[test]
fn growth_separates_the_activity_window_from_the_rate_denominators() {
    let page = growth(rates(), json!("trend"), element).unwrap();
    let rows = &page["rows"];
    assert_eq!(rows[0]["rows"][0]["props"]["children"], "Analytics");
    assert_eq!(
        rows[0]["rows"][1]["props"]["children"],
        "User growth, sign-in methods, and security posture."
    );
    assert_eq!(
        rows[1]["props"]["className"],
        "grid grid-cols-1 gap-4 sm:grid-cols-3"
    );
    assert_eq!(
        rows[2]["props"]["className"],
        "grid grid-cols-1 gap-4 sm:grid-cols-2"
    );
    let counts = &rows[1]["rows"];
    assert_eq!(text(&counts[0]), ["Total users", "620"]);
    assert_eq!(text(&counts[1]), ["New in last 7 days", "7", "sample"]);
    assert_eq!(text(&counts[2]), ["New in last 30 days", "33", "sample"]);
    let ratios = &rows[2]["rows"];
    assert_eq!(
        text(&ratios[0]),
        ["Email verification rate", "25%", "2 of 8", "sample"]
    );
    assert_eq!(
        text(&ratios[1]),
        ["MFA adoption rate", "50%", "3 of 6", "refreshed"]
    );
    assert_eq!(rows[3], "trend");
}

#[test]
fn empty_caveats_and_missing_ratios_do_not_leave_blank_lines() {
    let mut data = rates();
    data.sample = Some(String::new());
    data.verification.sub = Some(String::new());
    data.mfa.sub = None;
    data.mfa.hint = None;
    let page = growth(data, Value::Null, element).unwrap();
    let ratios = &page["rows"][2]["rows"];
    assert_eq!(text(&ratios[0]), ["Email verification rate", "25%"]);
    assert_eq!(text(&ratios[1]), ["MFA adoption rate", "50%"]);
}

#[test]
fn a_failed_element_stops_the_summary_at_that_position() {
    for analytics in [true, false] {
        let size = if analytics { 27 } else { 21 };
        for fail_at in 1..=size + 1 {
            let mut visits = 0;
            let draw = |_: &str, _: Value, _: Vec<()>| {
                visits += 1;
                if visits == fail_at {
                    Err(visits)
                } else {
                    Ok(())
                }
            };
            let result = if analytics {
                growth(rates(), (), draw)
            } else {
                overview(summary(), (), draw)
            };
            if fail_at <= size {
                assert_eq!(result, Err(fail_at));
                assert_eq!(visits, fail_at);
            } else {
                assert_eq!(result, Ok(()));
                assert_eq!(visits, size);
            }
        }
    }
}

#[test]
fn signup_rows_keep_their_avatar_and_columns_in_order() {
    for (id, shade) in [('c', "green"), ('a', "violet"), ('b', "amber")] {
        let row = signup(&[id as u16], element).unwrap();
        assert_eq!(row["tag"], "tr");
        let cells = &row["rows"];
        let name = &cells[0]["rows"][0];
        let badge = &name["rows"][0];
        assert_eq!(name["tag"], "span");
        assert_eq!(badge["tag"], "Avatar");
        assert_eq!(badge["props"]["aria-hidden"], true);
        assert_eq!(
            badge["props"]["style"],
            json!({
                "background":format!("var(--avatar-{shade}-bg)"),
                "color":format!("var(--avatar-{shade}-ink)")
            })
        );
        assert_eq!(name["rows"][1]["tag"], "Account");
        assert_eq!(cells[1]["rows"][0]["tag"], "Methods");
        assert_eq!(cells[2]["rows"][0]["tag"], "Joined");
        assert_eq!(cells.as_array().unwrap().len(), 3);
    }
}

#[test]
fn activity_remains_available_with_or_without_new_signups() {
    for records in [None, Some(json!(["first", "second"]))] {
        let page = recent(records.clone(), json!("timeline"), element).unwrap();
        let sections = &page["rows"];
        for (i, title, path, action) in [
            (0usize, "Recent signups", "/users", "View all →"),
            (1, "Recent admin activity", "/audit", "Audit log →"),
        ] {
            assert_eq!(sections[i]["tag"], "section");
            let header = &sections[i]["rows"][0]["rows"];
            assert_eq!(header[0]["tag"], "h2");
            assert_eq!(header[0]["props"]["children"], title);
            assert_eq!(header[1]["tag"], "Link");
            assert_eq!(header[1]["props"]["href"], path);
            assert_eq!(header[1]["props"]["children"], action);
        }
        assert_eq!(sections[1]["rows"][1], "timeline");
        let content = &sections[0]["rows"][1];
        if let Some(users) = records {
            assert_eq!(content["props"]["className"], "overflow-x-auto");
            let table = &content["rows"][0];
            assert_eq!(table["tag"], "table");
            let header = &table["rows"][0];
            assert_eq!(header["tag"], "thead");
            let labels = header["rows"][0]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|th| {
                    assert_eq!(th["tag"], "th");
                    th["props"]["children"].as_str().unwrap()
                })
                .collect::<Vec<_>>();
            assert_eq!(labels, ["Email", "Login method", "Joined"]);
            let body = &table["rows"][1];
            assert_eq!(body["tag"], "tbody");
            assert_eq!(body["rows"], json!([users]));
        } else {
            assert_eq!(content["props"]["children"], "No signups yet.");
            assert_eq!(content["rows"], json!([]));
        }
    }
}

#[test]
fn a_failed_recent_item_stops_its_panel() {
    for (view, size) in [("row", 9), ("empty", 10), ("table", 17)] {
        for target in 1..=size + 1 {
            let mut visits = 0;
            let draw = |_: &str, _: Value, _: Vec<()>| {
                visits += 1;
                if visits == target {
                    Err(visits)
                } else {
                    Ok(())
                }
            };
            let result = match view {
                "row" => signup(&[], draw),
                "empty" => recent(None, (), draw),
                _ => recent(Some(()), (), draw),
            };
            assert_eq!(visits, target.min(size));
            assert_eq!(result, if target > size { Ok(()) } else { Err(target) });
        }
    }
}
