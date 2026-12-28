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
