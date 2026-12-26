use serde_json::{Value, json};
use superadmin::adminpage::{Child, last_admin, page, priority};

#[test]
fn last_admin_uses_holder_count_before_row_filtering() {
    assert!(last_admin(1.0));
    assert!(!last_admin(2.0));
}

#[test]
fn caller_precedes_bootstrap_then_other_accounts() {
    let ranks = [
        priority(true, true),
        priority(true, false),
        priority(false, true),
        priority(false, false),
    ];
    assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]));
}

fn tree(count: u32) -> Value {
    page(count, |tag, mut props, children| {
        if !children.is_empty() {
            props["children"] = Value::Array(
                children
                    .into_iter()
                    .map(|child| match child {
                        Child::Element(node) => node,
                        Child::Text(text) => json!(text),
                    })
                    .collect(),
            );
        }
        Ok::<_, ()>(json!({"tag":tag, "props":props}))
    })
    .unwrap()
}

#[test]
fn visible_count_preserves_four_children() {
    for (count, suffix) in [(0, "s"), (1, ""), (2, "s")] {
        let page = tree(count);
        assert_eq!(
            page["props"]["children"][1]["props"]["children"][0]["props"]["children"],
            json!([count, " super admin", suffix, "."])
        );
    }
}

#[test]
fn header_invitation_and_table_keep_their_positions() {
    let page = tree(2);
    assert_eq!(page["tag"], "div");
    assert_eq!(page["props"]["className"], "flex flex-col gap-[22px]");
    let parts = &page["props"]["children"];
    assert_eq!(parts[0]["tag"], "header");
    let header = &parts[0]["props"]["children"];
    assert_eq!(header[0]["props"]["children"], "Admins");
    assert_eq!(
        header[1]["props"]["children"],
        "All accounts with super-admin access to this panel. Bootstrap accounts carry a shield and are protected from revocation."
    );
    let banner = &parts[1]["props"]["children"];
    assert_eq!(
        banner[1],
        "New admins join via an invite link or the bootstrap email list."
    );
    assert_eq!(banner[2]["tag"], "Link");
    let link = &banner[2]["props"];
    assert_eq!(link["href"], "/invites");
    assert_eq!(link["children"][0]["tag"], "IoPersonAddOutline");
    assert_eq!(link["children"][0]["props"]["aria-hidden"], true);
    assert_eq!(link["children"][1]["props"]["children"], "Invite admin");
    assert_eq!(parts[2]["tag"], "AdminsTable");
}

#[test]
fn rendering_stops_on_component_failure() {
    let mut visited = vec![];
    let result = page(1, |tag, _, _| {
        visited.push(tag);
        if tag == "Link" { Err("link") } else { Ok(()) }
    });
    assert_eq!(result, Err("link"));
    assert_eq!(visited.last(), Some(&"Link"));
}
