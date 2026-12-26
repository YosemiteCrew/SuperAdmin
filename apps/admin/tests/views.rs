use serde_json::{Value, json};
use superadmin::views::missing_page;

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
