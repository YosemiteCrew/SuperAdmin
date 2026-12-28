use serde_json::{Value, json};
use superadmin::orgdetail::{Activity, Frequency, activity, plan, top_actions};

#[test]
fn default_links_and_flags_are_exact() {
    let p = plan("true", " 1", "");
    assert!(!p.demo && !p.corroborate);
    assert_eq!(p.environment_query, "");
    assert_eq!(p.checks_query, "?checks=1");
    assert_eq!(p.activity_limit, 50);
    assert!(plan("", "1", "").corroborate);
}

#[test]
fn only_checks_link_carries_demo() {
    let p = plan("1", "", "development");
    assert!(p.demo && !p.corroborate);
    assert_eq!(p.environment_query, "?env=development");
    assert_eq!(p.checks_query, "?checks=1&demo=1&env=development");
    assert_eq!(
        plan("", "1", "development").checks_query,
        "?checks=1&env=development"
    );
}

#[test]
fn activity_keeps_first_seen_order_at_cutoff() {
    assert!(top_actions(&[]).is_empty());
    let entries = [5, 2, 0, 1, 4, 3, 4, 3, 3].map(|key| (key, key));
    assert_eq!(top_actions(&entries), [(3, 3), (4, 2), (5, 1), (2, 1)]);
    assert_eq!(top_actions(&[(1, 1), (2, 1)]), [(2, 2), (1, 1)]);
}

fn sample(name: Option<&str>, with_actions: bool) -> Activity<Value> {
    let mut actions = Vec::new();
    if with_actions {
        actions.push(Frequency {
            key: json!("org.verify"),
            count: json!(3),
            label: json!("Verified business"),
        });
        actions.push(Frequency {
            key: json!("legacy"),
            count: json!(2),
            label: json!("legacy"),
        });
    }
    Activity {
        href: "/organizations/a%2Fb?env=development".into(),
        name: name.map(Value::from),
        heading: name
            .filter(|s| !s.is_empty())
            .map(|s| json!(format!("{s} - Activity"))),
        limit: json!(50),
        actions,
    }
}

fn paint(page: Activity<Value>) -> Value {
    activity(page, &mut |tag, props, key, children| {
        Ok::<_, ()>(if tag == "Text" {
            props
        } else {
            json!({"tag":tag, "props":props, "key":key, "children":children})
        })
    })
    .unwrap()
}

#[test]
fn activity_shows_counts_in_order_and_links_to_full_history() {
    let view = paint(sample(Some("Clinic"), true));
    let body = &view["children"];
    assert_eq!(view["tag"], "div");
    assert_eq!(body.as_array().unwrap().len(), 5);
    let back = &body[0]["children"][0];
    assert_eq!(back["tag"], "Link");
    assert_eq!(
        back["props"]["href"],
        "/organizations/a%2Fb?env=development"
    );
    assert_eq!(back["children"], json!(["← Back to ", "Clinic"]));
    let header = &body[1]["children"];
    assert_eq!(header[0]["tag"], "h1");
    assert_eq!(header[0]["children"], json!(["Clinic - Activity"]));
    assert_eq!(
        header[1]["children"],
        json!([
            "Admin actions targeting this organization (last ",
            50,
            " events)."
        ])
    );
    let cards = &body[2]["children"];
    assert_eq!(cards.as_array().unwrap().len(), 2);
    assert_eq!(cards[0]["key"], "org.verify");
    assert_eq!(cards[0]["children"][0]["children"], json!([3]));
    assert_eq!(
        cards[0]["children"][1]["children"],
        json!(["Verified business"])
    );
    assert_eq!(cards[1]["key"], "legacy");
    assert_eq!(cards[1]["children"][0]["children"], json!([2]));
    assert_eq!(cards[1]["children"][1]["children"], json!(["legacy"]));
    let footer = &body[4]["children"];
    assert_eq!(footer[4]["props"]["href"], "/audit");
    assert_eq!(footer[4]["props"]["children"], "audit log");
    assert_eq!(footer[4]["tag"], "Link");
    assert_eq!(
        footer,
        &json!([
            "Showing the most recent ",
            50,
            " events. Full history is in the",
            " ",
            footer[4],
            "."
        ])
    );
}

#[test]
fn empty_history_preserves_the_timeline_and_distinguishes_an_empty_name() {
    for (name, label) in [(None, "organization"), (Some(""), "")] {
        let view = paint(sample(name, false));
        let body = &view["children"];
        assert_eq!(body.as_array().unwrap().len(), 4);
        assert_eq!(body[0]["children"][0]["children"][1], label);
        assert_eq!(
            body[1]["children"][0]["children"][0],
            "Organization activity"
        );
        let history = &body[2]["children"];
        assert_eq!(history[0]["tag"], "h2");
        assert_eq!(history[0]["props"]["children"], "Event history");
        assert_eq!(history[1]["tag"], "Timeline");
        assert_eq!(
            history[1]["props"],
            json!({
                "showTarget":false,
                "emptyMessage":"No admin actions have been recorded for this organization yet."
            })
        );
    }
}

#[test]
fn activity_stops_at_each_failed_render() {
    for (name, cards) in [(None, false), (Some("Clinic"), true)] {
        let mut steps = Vec::new();
        activity(sample(name, cards), &mut |tag, _, _, _| {
            steps.push(tag);
            Ok::<_, ()>(Value::Null)
        })
        .unwrap();
        assert_eq!(steps.last(), Some(&"div"));
        for stop in 0..steps.len() {
            let mut seen = Vec::new();
            let result = activity(sample(name, cards), &mut |tag, _, _, _| {
                seen.push(tag);
                if seen.len() == stop + 1 {
                    Err(tag)
                } else {
                    Ok(Value::Null)
                }
            });
            assert_eq!(result, Err(steps[stop]));
            assert_eq!(seen, steps[..=stop]);
        }
    }
}
