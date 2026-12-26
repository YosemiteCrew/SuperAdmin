use serde_json::{Value, json};
use superadmin::shellpages::{Campaign, campaign, dashboard};

fn node(tag: &str, props: Value, children: Vec<Value>) -> Result<Value, ()> {
    Ok(json!([tag, props, children]))
}

#[test]
fn dashboard_places_content_between_navigation_and_palette() {
    let root = dashboard(&mut node).unwrap();
    assert_eq!(
        root,
        json!(["div",{"className":"shellRoot"},[
            ["Sidebar",{},[]],
            ["div",{"className":"shellMain"},[
                ["Header",{},[]],
                ["main",{"id":"main-content","className":"shellContent","tabIndex":-1},[["Children",{},[]]]]
            ]],
            ["CommandPalette",{},[]]
        ]])
    );
}

#[test]
fn campaign_headers_share_navigation_but_keep_distinct_content() {
    let compose = campaign(Campaign::Compose, &mut node).unwrap();
    let discord = campaign(Campaign::Discord, &mut node).unwrap();
    for page in [&compose, &discord] {
        assert_eq!(page[1]["className"], "flex flex-col gap-[22px]");
        let header = &page[2][0];
        assert_eq!(header[0], "header");
        let link = &header[2][0];
        assert_eq!(link[0], "Link");
        assert_eq!(link[1]["href"], "/crm");
        assert_eq!(link[1]["children"], "← Back to CRM");
    }
    assert_eq!(compose[2][0][2][1][1]["children"], "New campaign");
    assert_eq!(compose[2][1][0], "ComposeForm");
    let intro = &discord[2][0][2][1];
    assert_eq!(intro[2][0][1]["children"], "Discord");
    assert_eq!(
        intro[2][1][1]["children"],
        "Post campaign notifications and manual announcements to your Discord channel."
    );
    assert_eq!(discord[2][1][0], "DiscordSettings");
}

#[test]
fn failed_header_stops_before_client_slot() {
    let mut calls = vec![];
    let result = campaign(Campaign::Compose, &mut |tag, _, _: Vec<()>| {
        calls.push(tag);
        if tag == "header" {
            Err("render")
        } else {
            Ok(())
        }
    });
    assert_eq!(result, Err("render"));
    assert_eq!(calls, ["Link", "h1", "header"]);
}
