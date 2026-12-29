use serde_json::json;
use superadmin::forbidden::forbidden_page;

#[test]
fn renders_focus_target_and_ordered_content() {
    let page = forbidden_page(|tag, props, children: Vec<serde_json::Value>| {
        Ok::<_, ()>(json!([tag, props, children]))
    })
    .unwrap();
    assert_eq!(page[0], "main");
    assert_eq!(page[1]["id"], "main-content");
    assert_eq!(page[1]["tabIndex"], -1);
    assert_eq!(
        page[1]["className"],
        "flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center"
    );
    assert_eq!(
        page[1]["style"]["background"],
        "radial-gradient(circle at 50% 30%, var(--auth-glow-1), transparent 50%), linear-gradient(180deg, var(--screen), var(--page))"
    );
    let children = page[2].as_array().unwrap();
    assert_eq!(children.len(), 4);
    assert_eq!(children[0][0], "span");
    assert_eq!(children[0][1]["aria-hidden"], "true");
    assert_eq!(children[0][2], json!([["Lock", {"size": 27}, []]]));
    assert_eq!(children[1][0], "h1");
    assert_eq!(children[1][1]["children"], "Access denied");
    assert_eq!(
        children[1][1]["style"]["fontFamily"],
        "var(--font-serif-display)"
    );
    assert_eq!(children[2][0], "p");
    assert_eq!(
        children[2][1]["children"],
        "Your account doesn’t have Super Admin access. If you believe this is a mistake, contact a platform administrator."
    );
    assert_eq!(children[3], json!(["SignOutButton", {}, []]));
}

#[test]
fn stops_at_each_failed_element() {
    let order = ["Lock", "span", "h1", "p", "SignOutButton", "main"];
    for (index, expected) in order.iter().enumerate() {
        let mut calls = Vec::new();
        let result = forbidden_page(|tag, _, _| {
            calls.push(tag);
            if calls.len() == index + 1 {
                Err(tag)
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err(*expected));
        assert_eq!(calls, order[..=index]);
    }
}
