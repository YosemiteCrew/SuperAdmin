use serde_json::{json, to_value};
use superadmin::orgindicators::{badge, panel, tab};

#[test]
fn panel_keeps_all_signals_and_reminder() {
    let view = panel();
    assert_eq!(view.heading, "Pre-verification checks");
    assert_eq!(
        view.reminder,
        "Automated signals only — confirm authoritative details (tax ID, licences) before verifying."
    );
    assert_eq!(
        to_value(view.icons).unwrap(),
        json!({"pass":"✓","warn":"!","fail":"✕","skipped":"–"})
    );
}

#[test]
fn badge_marks_only_corroborated_results() {
    for (marked, prefix) in [(true, "✓ "), (false, "")] {
        let flag = badge(marked);
        assert_eq!(flag.prefix, prefix);
        assert_eq!(
            flag.title,
            "Automatic pre-verification of the details this business entered"
        );
    }
}

#[test]
fn unavailable_overrides_selection() {
    for selected in [false, true] {
        for (production, setting) in [
            (true, "NEXT_PUBLIC_API_URL"),
            (false, "NEXT_PUBLIC_DEV_API_URL"),
        ] {
            assert_eq!(
                to_value(tab(false, selected, production)).unwrap(),
                json!({"kind":"disabled","title":format!("Not configured on this host — set {setting}")})
            );
        }
    }
}

#[test]
fn only_current_link_has_aria_marker() {
    for production in [true, false] {
        assert_eq!(
            to_value(tab(true, true, production)).unwrap(),
            json!({"kind":"current","aria":"page"})
        );
        assert_eq!(
            to_value(tab(true, false, production)).unwrap(),
            json!({"kind":"link"})
        );
    }
}
