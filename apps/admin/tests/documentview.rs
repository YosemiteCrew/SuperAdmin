use serde_json::{json, to_value};
use superadmin::documentview::{document_view, skip_link};

#[test]
fn metadata_uses_the_same_versioned_logo_for_all_selectors() {
    let view = document_view();
    assert_eq!(view.title_prefix, "%s - ");
    assert_eq!(
        view.description,
        "Yosemite Crew internal management dashboard"
    );
    assert_eq!(
        to_value(view.icons).unwrap(),
        json!({
            "icon": "/yosemite-crew-logo.png?v=2",
            "shortcut": "/yosemite-crew-logo.png?v=2",
            "apple": "/yosemite-crew-logo.png?v=2",
        })
    );
}

#[test]
fn skip_precedes_provider_in_the_document() {
    let view = to_value(document_view()).unwrap();
    assert_eq!(view["lang"], "en");
    assert_eq!(view["suppressHydrationWarning"], true);
    assert_eq!(view["body"], json!(["skip", "provider"]));
}

#[test]
fn link_names_the_main_focus_target() {
    assert_eq!(
        to_value(skip_link()).unwrap(),
        json!({
            "href": "#main-content",
            "label": "Skip to main content",
        })
    );
}
