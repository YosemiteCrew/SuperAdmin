use serde_json::{Value, json};
use superadmin::orgdetail::{
    Activity, Checks, Frequency, Profile, activity, plan, profile, top_actions,
};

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

fn element(
    tag: &'static str,
    props: Value,
    key: Option<Value>,
    children: Vec<Value>,
) -> Result<Value, ()> {
    Ok(if tag == "Text" {
        props
    } else {
        json!({"tag":tag, "props":props, "key":key, "children":children})
    })
}

fn paint(page: Activity<Value>) -> Value {
    activity(page, &mut element).unwrap()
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

type Frame<'a> =
    dyn FnMut(&'static str, Value, Option<Value>, Vec<Value>) -> Result<Value, &'static str> + 'a;

fn check_stops(render: impl Fn(&mut Frame<'_>) -> Result<Value, &'static str>) {
    let mut steps = Vec::new();
    render(&mut |tag, _, _, _| {
        steps.push(tag);
        Ok(Value::Null)
    })
    .unwrap();
    assert_eq!(steps.last(), Some(&"div"));
    for stop in 0..steps.len() {
        let mut seen = Vec::new();
        let result = render(&mut |tag, _, _, _| {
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

#[test]
fn activity_stops_at_each_failed_render() {
    for (name, cards) in [(None, false), (Some("Clinic"), true)] {
        check_stops(|draw| activity(sample(name, cards), draw));
    }
}

fn organization(checked: bool) -> Profile<Value> {
    Profile {
        activity_href: "/organizations/1/activity".into(),
        avatar: json!("avatar"),
        name: json!("Clinic"),
        badge_class: "pending".into(),
        badge: json!("Pending"),
        id: json!("site-1"),
        checks: if checked {
            Checks::Shown {
                flag: json!("flag"),
                panel: json!("panel"),
            }
        } else {
            Checks::Pending("/organizations/1?checks=1".into())
        },
        actions: json!("actions"),
        identity: [1, 2, 3, 4].map(Value::from),
        contact: [5, 6, 7].map(Value::from),
        compliance: [8, 9, 10].map(Value::from),
        activity: [11, 12, 13, 14].map(Value::from),
        members: json!("roster"),
        notes: json!("notes"),
    }
}

fn display(org: Option<Profile<Value>>) -> Vec<Value> {
    let mut view = profile("/organizations", org, &mut element).unwrap();
    assert_eq!(view["tag"], "div");
    view["children"].take().as_array().unwrap().clone()
}

#[test]
fn unavailable_profile_has_a_return_link_and_no_detail_sections() {
    let body = display(None);
    assert_eq!(body.len(), 2);
    assert_eq!(body[0]["tag"], "Link");
    assert_eq!(body[0]["props"]["href"], "/organizations");
    assert_eq!(body[0]["props"]["children"], "← Back to organizations");
    let text = &body[1]["children"];
    assert_eq!(
        text[0],
        "Couldn't load this organization. It will be available once the"
    );
    assert_eq!(text[1], " ");
    assert_eq!(
        text[2]["props"]["children"],
        "/v1/super-admin/businesses/:id"
    );
    assert_eq!(text[3], " endpoint is connected.");
}

#[test]
fn profile_places_check_results_before_identity_and_retains_all_controls() {
    for checked in [true, false] {
        let body = display(Some(organization(checked)));
        assert_eq!(body.len(), 8 + usize::from(checked));
        assert_eq!(
            body[0]["props"]["className"],
            "flex items-center justify-between"
        );
        assert_eq!(
            body[0]["children"][1]["props"]["href"],
            "/organizations/1/activity"
        );
        let title = &body[1]["children"][0]["children"];
        assert_eq!(title[0], "avatar");
        let line = &title[1]["children"][0]["children"];
        assert_eq!(line[0]["children"][0], "Clinic");
        assert_eq!(line[1]["children"][0], "Pending");
        assert!(
            line[1]["props"]["className"]
                .as_str()
                .unwrap()
                .ends_with(" pending")
        );
        assert_eq!(title[1]["children"][1]["children"][0], "site-1");
        let controls = &body[1]["children"][1]["children"];
        assert_eq!(controls[1], "actions");
        if checked {
            assert_eq!(controls[0], "flag");
            assert_eq!(body[2], "panel");
        } else {
            assert_eq!(controls[0]["tag"], "Link");
            assert_eq!(controls[0]["props"]["href"], "/organizations/1?checks=1");
        }
        assert_eq!(
            body[body.len() - 6]["children"][0]["props"]["children"],
            "Identity"
        );
    }
}

#[test]
fn profile_pairs_each_field_with_its_label_and_keeps_members_and_notes_separate() {
    let body = display(Some(organization(false)));
    let sections = &body[2..];
    let headings = sections
        .iter()
        .map(|s| s["children"][0]["props"]["children"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        headings,
        [
            "Identity",
            "Contact",
            "Compliance",
            "Activity",
            "Members",
            "Internal notes"
        ]
    );
    let mut pairs = Vec::new();
    for section in &sections[..4] {
        let list = &section["children"][1];
        assert_eq!(list["tag"], "dl");
        for item in list["children"].as_array().unwrap() {
            let row = if item["props"]["className"] == "sm:col-span-2" {
                assert_eq!(pairs.len(), 6);
                &item["children"][0]
            } else {
                assert_ne!(pairs.len(), 6);
                item
            };
            let pair = &row["children"];
            assert_eq!(pair[0]["tag"], "dt");
            assert_eq!(pair[1]["tag"], "dd");
            let value = &pair[1]["children"][0];
            assert_eq!(value["tag"], "Value");
            pairs.push((
                pair[0]["props"]["children"].as_str().unwrap(),
                value["children"][0].as_u64().unwrap(),
            ));
        }
    }
    assert_eq!(
        pairs,
        [
            ("Type", 1),
            ("Sub-type", 2),
            ("Tax ID", 3),
            ("DUNS number", 4),
            ("Phone", 5),
            ("Website", 6),
            ("Address", 7),
            ("Health & safety cert", 8),
            ("Animal welfare cert", 9),
            ("Fire & emergency cert", 10),
            ("Members", 11),
            ("Rating", 12),
            ("Created", 13),
            ("Last updated", 14)
        ]
    );
    assert_eq!(sections[4]["children"][1], "roster");
    assert_eq!(sections[5]["children"][1], "notes");
}

#[test]
fn profile_propagates_each_failed_element_without_advancing() {
    for state in [None, Some(false), Some(true)] {
        check_stops(|draw| profile("/", state.map(organization), draw));
    }
}
