use serde_json::{Value, json};
use superadmin::views::missing_page;

#[test]
fn missing_page_returns_the_first_failed_element_without_building_its_parents() {
    let order = ["h1", "p", "Link", "div", "main"];
    for (standalone, count) in [(false, 4), (true, 5)] {
        for fail_at in 0..=count {
            let mut visits = Vec::new();
            let result = missing_page(standalone, |tag, _, _: Vec<()>| {
                let i = visits.len();
                visits.push(tag);
                if i == fail_at { Err((i, tag)) } else { Ok(()) }
            });
            let expected = if fail_at == count {
                Ok(())
            } else {
                Err((fail_at, order[fail_at]))
            };
            assert_eq!(result, expected);
            assert_eq!(visits, order[..count.min(fail_at + 1)]);
        }
    }
}

fn page(standalone: bool) -> Value {
    missing_page(standalone, |tag, props, children: Vec<Value>| {
        Ok::<_, ()>(json!([tag, props, children]))
    })
    .unwrap()
}

#[test]
fn the_panel_and_standalone_page_share_one_message_and_one_main_landmark() {
    let content = page(false);
    assert_eq!(content[0], "div");
    assert_eq!(content[2].as_array().unwrap().len(), 3);
    let title = &content[2][0];
    assert_eq!(title[0], "h1");
    assert_eq!(title[1]["children"], "Page not found");
    let details = &content[2][1];
    assert_eq!(details[0], "p");
    assert_eq!(
        details[1]["children"],
        "There is nothing at this address. It may have been removed, or the link may be mistyped."
    );
    let link = &content[2][2];
    assert_eq!(link[0], "Link");
    assert_eq!(link[1]["children"], "Back to the dashboard");
    assert_eq!(link[1]["href"], "/dashboard");
    assert_eq!(
        page(true),
        json!(["main", {"id":"main-content","tabIndex":-1}, [content]])
    );
}

#[test]
fn loading_announces_progress_and_keeps_three_cards_and_five_rows() {
    let view = superadmin::views::dashboard_loading(|tag, props, children: Vec<Value>| {
        Ok::<_, ()>(json!([tag, props, children]))
    })
    .unwrap();
    assert_eq!(view[0], "output");
    assert_eq!(view[1]["aria-label"], "Loading");
    let sections = view[2].as_array().unwrap();
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0][2].as_array().unwrap().len(), 2);
    assert_eq!(
        sections[1][1]["className"],
        "grid grid-cols-1 gap-4 sm:grid-cols-3"
    );
    let cards = sections[1][2].as_array().unwrap();
    assert_eq!(cards.len(), 3);
    for (i, card) in cards.iter().enumerate() {
        assert_eq!(card[1]["key"], i);
        assert_eq!(card[2].as_array().unwrap().len(), 2);
    }
    let rows = sections[2][2].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    let widths = ["w-full", "w-[92%]", "w-[96%]", "w-[88%]", "w-[94%]"];
    for (row, width) in rows[1..].iter().zip(widths) {
        assert_eq!(row[1]["key"], width);
        assert_eq!(
            row[1]["className"],
            format!("rounded-full bg-[var(--inset)] h-[15px] {width}")
        );
    }
}

#[test]
fn loading_stops_on_the_first_failed_bar_card_row_or_container() {
    let mut order = ["div"; 21];
    order[20] = "output";
    for fail_at in 0..=order.len() {
        let mut visits = Vec::new();
        let result = superadmin::views::dashboard_loading(|tag, _, _: Vec<()>| {
            let i = visits.len();
            visits.push(tag);
            if i == fail_at { Err((i, tag)) } else { Ok(()) }
        });
        let expected = order
            .get(fail_at)
            .map_or(Ok(()), |&tag| Err((fail_at, tag)));
        assert_eq!(result, expected);
        assert_eq!(visits, order[..order.len().min(fail_at + 1)]);
    }
}

fn history_row(id: &str) -> superadmin::views::Note<Value> {
    superadmin::views::Note {
        id: json!(id),
        author: json!(format!("Author {id}")),
        time: json!(format!("Time {id}")),
        content: json!(format!("Body {id}")),
    }
}

#[test]
fn notes_are_keyed_by_id_and_preserve_the_supplied_order() {
    let history = superadmin::views::note_history(
        vec![history_row("b"), history_row("a")],
        |tag, props, key, children: Vec<Value>| Ok::<_, ()>(json!([tag, props, key, children])),
    )
    .unwrap();
    assert_eq!(history[0], "ul");
    assert_eq!(history[3].as_array().unwrap().len(), 2);
    for (index, id) in ["b", "a"].into_iter().enumerate() {
        let row = &history[3][index];
        assert_eq!(row[0], "li");
        assert_eq!(row[2], id);
        let heading = &row[3][0];
        assert_eq!(heading[0], "div");
        let labels = &heading[3];
        assert_eq!(labels[0][0], "span");
        assert_eq!(labels[0][3][0], format!("Author {id}"));
        assert_eq!(labels[1][0], "span");
        assert_eq!(labels[1][3][0], format!("Time {id}"));
        let body = &row[3][1];
        assert_eq!(body[0], "p");
        assert_eq!(
            body[1]["className"],
            "whitespace-pre-wrap text-[13.5px] text-[color:var(--ink)]"
        );
        assert_eq!(body[3][0], format!("Body {id}"));
    }
}

#[test]
fn empty_note_history_is_a_message_without_a_list() {
    let mut tags = vec![];
    let message =
        superadmin::views::note_history(vec![], |tag, props, key, children: Vec<Value>| {
            tags.push(tag);
            assert!(key.is_none());
            assert!(children.is_empty());
            Ok::<_, ()>(props)
        })
        .unwrap();
    assert_eq!(tags, ["p"]);
    assert_eq!(message["children"], "No notes yet.");
}

#[test]
fn a_failed_note_element_stops_before_later_elements() {
    for step in 1..=6 {
        let mut calls = 0;
        let result = superadmin::views::note_history(vec![history_row("first")], |_, _, _, _| {
            calls += 1;
            if calls == step {
                Err(step)
            } else {
                Ok(Value::Null)
            }
        });
        assert_eq!(result, Err(step));
        assert_eq!(calls, step);
    }
}

fn event(id: &str, policy: Option<&str>) -> superadmin::views::ConsentRow<Value> {
    superadmin::views::ConsentRow {
        id: json!(id),
        time: json!("2026-03-01T10:00:00.001Z"),
        category: json!(format!("Category {id}")),
        decision: json!(format!("Decision {id}")),
        source: json!("mobile"),
        policy: policy.map(Value::from),
    }
}

#[test]
fn the_consent_trail_preserves_tied_rows_and_distinguishes_empty_and_missing_policies() {
    let events = vec![
        event("c", Some("v3")),
        event("a", None),
        event("b", Some("")),
    ];
    let wrapper = superadmin::views::consent_trail(events, |tag, props, key, children| {
        Ok::<_, ()>(json!({"tag":tag, "props":props, "key":key, "children":children}))
    })
    .unwrap();
    assert_eq!(wrapper["tag"], "div");
    assert_eq!(wrapper["props"]["className"], "overflow-x-auto");
    let table = &wrapper["children"][0];
    assert_eq!(table["tag"], "table");
    assert_eq!(table["props"]["className"], "min-w-[760px] border-collapse");
    let parts = table["children"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0]["tag"], "thead");
    let titles = &parts[0]["children"][0];
    assert_eq!(titles["tag"], "tr");
    let headers = titles["children"].as_array().unwrap();
    assert_eq!(headers.len(), 5);
    for (header, expected) in headers
        .iter()
        .zip(["When", "Category", "Decision", "Source", "Policy"])
    {
        assert_eq!(header["tag"], "th");
        assert_eq!(header["props"]["children"], expected);
    }
    assert_eq!(parts[1]["tag"], "tbody");
    let rows = parts[1]["children"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (id, row) in ["c", "a", "b"].into_iter().zip(rows) {
        assert_eq!(row["tag"], "tr");
        assert_eq!(row["key"], id);
        let cells = row["children"].as_array().unwrap();
        assert_eq!(cells.len(), 5);
        assert!(cells.iter().all(|cell| cell["tag"] == "td"));
        assert_eq!(cells[0]["children"][0], "2026-03-01T10:00:00.001Z");
        assert_eq!(cells[1]["children"][0], format!("Category {id}"));
        assert_eq!(cells[2]["children"][0], format!("Decision {id}"));
        assert_eq!(cells[3]["children"][0], "mobile");
    }
    assert_eq!(rows[0]["children"][4]["children"], json!(["v3"]));
    assert_eq!(rows[1]["children"][4]["children"], json!([]));
    assert_eq!(rows[1]["children"][4]["props"]["children"], "—");
    assert_eq!(rows[2]["children"][4]["children"], json!([""]));
}

#[test]
fn no_consent_decisions_render_a_single_message() {
    let mut count = 0;
    let message =
        superadmin::views::consent_trail(vec![], |tag, props, key, children: Vec<Value>| {
            count += 1;
            assert_eq!(tag, "p");
            assert!(key.is_none() && children.is_empty());
            Ok::<_, ()>(props)
        })
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(message["children"], "No consent events for this subject.");
}

#[test]
fn failures_in_any_consent_column_or_container_stop_rendering() {
    for step in 1..=16 {
        let mut calls = 0;
        let result = superadmin::views::consent_trail(vec![event("a", None)], |_, _, _, _| {
            calls += 1;
            if calls == step {
                Err(step)
            } else {
                Ok(Value::Null)
            }
        });
        assert_eq!(result, Err(step));
        assert_eq!(calls, step);
    }
    let empty = superadmin::views::consent_trail(vec![], |_, _, _, _: Vec<Value>| Err("message"));
    assert_eq!(empty, Err("message"));
}

fn register_subject(id: &str, reference: Option<&str>) -> superadmin::views::ConsentSubject<Value> {
    superadmin::views::ConsentSubject {
        id: json!(id),
        name: json!(format!("name-{id}")),
        reference: reference.map(Value::from),
        analytics: json!(format!("analytics-{id}")),
        marketing: json!(format!("marketing-{id}")),
        updated: json!(format!("time-{id}")),
        history: json!(format!("history-{id}")),
    }
}

fn register(available: bool) -> superadmin::views::ConsentRegister<Value> {
    use superadmin::views::{ConsentRegister, ConsentResults};
    ConsentRegister {
        icon: json!("search-icon"),
        input: json!("search-field"),
        results: if available {
            ConsentResults::Subjects(vec![
                register_subject("z", Some("")),
                register_subject("a", None),
            ])
        } else {
            ConsentResults::Empty(json!("No result for <subject>"))
        },
        next: available.then(|| json!("next-page")),
    }
}

fn render_register(available: bool) -> Value {
    superadmin::views::consent_register(register(available), |tag, props, key, children| {
        Ok::<_, ()>(json!({"tag":tag, "props":props, "key":key, "children":children}))
    })
    .unwrap()
}

#[test]
fn the_register_passes_search_and_pagination_controls_through_in_order() {
    let result = render_register(true);
    assert_eq!(result["tag"], "div");
    let sections = result["children"].as_array().unwrap();
    assert_eq!(sections.len(), 4);
    assert_eq!(sections[0]["tag"], "header");
    assert_eq!(sections[0]["children"][0]["props"]["children"], "Consent");
    let form = &sections[1];
    assert_eq!(form["tag"], "form");
    assert_eq!(form["props"]["method"], "get");
    assert_eq!(form["props"]["action"], "/consent");
    assert_eq!(
        form["children"][0]["children"],
        json!(["search-icon", "search-field"])
    );
    let button = &form["children"][1];
    assert_eq!(button["tag"], "button");
    assert_eq!(button["props"]["type"], "submit");
    assert_eq!(button["children"][0]["props"]["children"], "Search");
    assert_eq!(sections[2]["tag"], "section");
    let next = &sections[3];
    assert_eq!(next["tag"], "nav");
    assert_eq!(next["props"]["aria-label"], "Pagination");
    assert_eq!(next["children"], json!(["next-page"]));
}

#[test]
fn the_register_keeps_both_states_and_the_history_link_with_their_subject() {
    let result = render_register(true);
    let wrapper = &result["children"][2]["children"][0];
    assert_eq!(wrapper["props"]["className"], "overflow-x-auto");
    let table = &wrapper["children"][0];
    assert_eq!(table["tag"], "table");
    assert_eq!(table["props"]["className"], "min-w-[880px] border-collapse");
    let headers = table["children"][0]["children"][0]["children"]
        .as_array()
        .unwrap();
    assert_eq!(
        headers
            .iter()
            .map(|th| th["props"]["children"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "Subject",
            "Analytics",
            "Marketing",
            "Updated",
            "Audit trail"
        ]
    );
    for (i, column) in headers.iter().enumerate() {
        assert_eq!(
            column["props"]["className"]
                .as_str()
                .unwrap()
                .ends_with(" text-right"),
            i == 4
        );
    }
    let rows = table["children"][1]["children"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for (id, row) in ["z", "a"].into_iter().zip(rows) {
        assert_eq!(row["key"], id);
        let cells = row["children"].as_array().unwrap();
        assert_eq!(cells.len(), 5);
        let identity = &cells[0]["children"][0]["children"];
        assert_eq!(identity[0]["children"][0], format!("name-{id}"));
        let class = identity[0]["props"]["className"].as_str().unwrap();
        if id == "z" {
            assert_eq!(identity[1]["children"], json!([""]));
            assert!(class.ends_with("text-[color:var(--ink)]"));
        } else {
            assert_eq!(identity[1]["children"], json!([]));
            assert_eq!(identity[1]["props"]["children"], "anonymous");
            assert!(class.ends_with("text-[color:var(--ink-faint)]"));
        }
        for (cell, what) in cells[1..]
            .iter()
            .zip(["analytics", "marketing", "time", "history"])
        {
            assert_eq!(cell["tag"], "td");
            assert_eq!(cell["children"][0], format!("{what}-{id}"));
        }
    }
}

#[test]
fn empty_search_preserves_the_message_and_notice_without_a_page_link() {
    let result = render_register(false);
    let section = &result["children"][2]["children"];
    assert_eq!(section[0]["tag"], "p");
    assert_eq!(section[0]["children"], json!(["No result for <subject>"]));
    assert!(
        section[1]["props"]["children"]
            .as_str()
            .unwrap()
            .starts_with("Events are never edited or deleted.")
    );
    assert_eq!(result["children"][3]["children"], json!([]));
}

#[test]
fn the_register_propagates_each_failed_element_without_continuing() {
    for (available, total) in [(true, 39), (false, 12)] {
        for position in 1..=total {
            let mut visits = 0;
            let response =
                superadmin::views::consent_register(register(available), |_, _, _, _| {
                    visits += 1;
                    if visits == position {
                        Err(position)
                    } else {
                        Ok(Value::Null)
                    }
                });
            assert_eq!(response, Err(position));
            assert_eq!(visits, position);
        }
    }
}

#[test]
fn consent_badges_keep_each_label_and_palette() {
    let result = superadmin::views::consent_badges(|tag, props| {
        assert_eq!(tag, "span");
        Ok::<_, ()>(props)
    })
    .unwrap();
    let expected = [
        ("granted", "Granted", "bg-[var(--avatar-green-bg)]"),
        ("withdrawn", "Withdrawn", "bg-[var(--danger-bg)]"),
        ("unset", "Not set", "bg-[var(--inset)]"),
    ];
    assert_eq!(result.len(), expected.len());
    for ((key, props), (state, text, background)) in result.into_iter().zip(expected) {
        assert_eq!(key, state);
        assert_eq!(props["children"], text);
        let class = props["className"].as_str().unwrap();
        assert!(class.contains("inline-flex rounded-full border "));
        assert!(
            class
                .split_ascii_whitespace()
                .any(|token| token == background)
        );
    }
}

#[test]
fn consent_badges_stop_at_the_first_render_error() {
    for stop in 1..=3 {
        let mut calls = 0;
        let result = superadmin::views::consent_badges(|_, _| {
            calls += 1;
            if calls == stop { Err(stop) } else { Ok(calls) }
        });
        assert_eq!(result, Err(stop));
        assert_eq!(calls, stop);
    }
}

fn detail(count: u32) -> superadmin::views::ConsentDetail<Value> {
    superadmin::views::ConsentDetail {
        back: json!("back"),
        header: json!("profile"),
        states: [json!("granted"), json!("unset")],
        latest: (count > 0).then(|| [json!("time"), json!("")]),
        reason: [json!("lock"), json!("caption")],
        count,
        trail: json!("log"),
    }
}

fn sections(count: u32) -> Value {
    superadmin::views::consent_detail(detail(count), |tag, props, children| {
        Ok::<_, ()>(json!([tag, props["children"], children]))
    })
    .unwrap()
}

#[test]
fn the_read_only_summary_preserves_both_categories_before_the_latest_record() {
    let view = sections(1);
    let columns = &view[2][2][2];
    let left = &columns[0][2];
    assert_eq!(view[2][0], json!(["div", null, ["back"]]));
    assert_eq!(view[2][1], "profile");
    assert_eq!(left[0][2][0], json!(["h2", "Current state", []]));
    assert_eq!(
        left[0][2][1][2],
        json!([
            ["div", null, [["span", "Analytics", []], "granted"]],
            ["div", null, [["span", "Marketing", []], "unset"]]
        ])
    );
    assert_eq!(left[1][2][0], json!(["h2", "Subject", []]));
    let rows = &left[1][2][1][2];
    assert_eq!(
        *rows,
        json!([
            [
                "div",
                null,
                [["span", "Last decision", []], ["span", null, ["time"]]]
            ],
            [
                "div",
                null,
                [["span", "Policy version", []], ["span", null, [""]]]
            ]
        ])
    );
    assert_eq!(left[2][2][0], json!(["h2", null, ["lock", "caption"]]));
    assert_eq!(
        left[2][2][1][1],
        "Consent can only be changed by the pet parent, in the app. The panel shows the evidence; it never edits it."
    );
    let trail = &columns[1][2];
    assert_eq!(trail[0][1], json!(["Audit trail (", 1, " event", "", ")"]));
    assert_eq!(trail[1], "log");
    assert_eq!(
        trail[2][1],
        "Ordered by sequence, newest first. Sequence order is exact even within the same millisecond."
    );
}

#[test]
fn subjects_without_an_event_have_no_facts_and_keep_the_audit_heading() {
    for count in [0, 2, 500] {
        let view = sections(count);
        let grid = &view[2][2][2];
        let left = grid[0][2].as_array().unwrap();
        assert_eq!(left.len(), if count == 0 { 2 } else { 3 });
        assert_eq!(left.last().unwrap()[2][0][2], json!(["lock", "caption"]));
        assert_eq!(
            grid[1][2][0][1],
            json!(["Audit trail (", count, " event", "s", ")"])
        );
    }
}

#[test]
fn detail_rendering_stops_at_each_failed_node() {
    for (count, total) in [(0, 17), (1, 26)] {
        for stop in 1..=total + 1 {
            let mut visits = 0;
            let result = superadmin::views::consent_detail(detail(count), |_, _, _| {
                visits += 1;
                if visits == stop {
                    Err(stop)
                } else {
                    Ok(Value::Null)
                }
            });
            assert_eq!(visits, stop.min(total));
            if stop <= total {
                assert_eq!(result, Err(stop));
            } else {
                assert_eq!(result, Ok(Value::Null));
            }
        }
    }
}

#[test]
fn the_subject_heading_keeps_the_account_link_distinct_from_the_identifier() {
    use superadmin::views::{AccountLabel, consent_heading};
    for linked in [false, true] {
        let account = if linked {
            AccountLabel::Linked(json!("account"))
        } else {
            AccountLabel::Unlinked(json!("none"))
        };
        let header = consent_heading(
            json!("AB"),
            json!("title"),
            json!("record"),
            account,
            |tag, props, children| {
                if tag == "h1" {
                    assert!(
                        props["className"]
                            .as_str()
                            .unwrap()
                            .split_whitespace()
                            .any(|class| class == "[overflow-wrap:anywhere]")
                    );
                }
                Ok::<_, ()>(json!([tag, props["aria-hidden"], children]))
            },
        )
        .unwrap();
        let status = if linked {
            json!("account")
        } else {
            json!(["p", null, ["none"]])
        };
        assert_eq!(
            header,
            json!([
                "header",
                null,
                [
                    [
                        "div",
                        null,
                        [
                            ["span", true, ["AB"]],
                            [
                                "div",
                                null,
                                [["h1", null, ["title"]], ["p", null, ["record"]]]
                            ]
                        ]
                    ],
                    status
                ]
            ])
        );
    }
}

#[test]
fn either_subject_heading_stops_if_a_child_cannot_be_rendered() {
    use superadmin::views::{AccountLabel, consent_heading};
    for (linked, count) in [(true, 6), (false, 7)] {
        for stop in 1..=count {
            let mut visits = 0;
            let status = if linked {
                AccountLabel::Linked(())
            } else {
                AccountLabel::Unlinked(())
            };
            let result = consent_heading((), (), (), status, |_, _, _| {
                visits += 1;
                if visits == stop { Err(stop) } else { Ok(()) }
            });
            assert_eq!(result, Err(stop));
            assert_eq!(visits, stop);
        }
    }
}
