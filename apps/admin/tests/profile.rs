use serde_json::{json, to_value};
use superadmin::profile::{input, names, session};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn first_name_is_required() {
    let last = units("z");
    assert_eq!(names(None, Some(&last)), None);
    for first in ["", " ", "\t\n\r", "\u{feff}\u{a0}\u{2028}\u{3000}"] {
        assert_eq!(names(Some(&units(first)), Some(&last)), None);
    }
}

#[test]
fn last_name_defaults_to_empty() {
    let first = units(" x ");
    let expected = units("x");
    for last in [None, Some(&[][..]), Some(&[0x2029, 0x20][..])] {
        assert_eq!(
            names(Some(&first), last),
            Some((expected.as_slice(), &[][..]))
        );
    }
}

#[test]
fn trims_js_whitespace_and_keeps_internal_units() {
    let first = units("\u{feff}\t界  Ω\n\u{a0}");
    let last = units("\u{3000}\u{85}\0\u{200b}\u{2029}");
    let (a, b) = names(Some(&first), Some(&last)).unwrap();
    assert_eq!(a, units("界  Ω"));
    assert_eq!(b, units("\u{85}\0\u{200b}"));
}

#[test]
fn trims_before_slicing_without_retrimming() {
    let first = units(&format!("  {} x ", "界".repeat(99)));
    let last = units(&"λ".repeat(101));
    let (a, b) = names(Some(&first), Some(&last)).unwrap();
    assert_eq!(a, units(&format!("{} ", "界".repeat(99))));
    assert_eq!(b, units(&"λ".repeat(100)));
}

#[test]
fn split_and_intact_surrogate_pairs() {
    let first = units(&format!("{}😀", "a".repeat(99)));
    let last = units(&format!("{}😀", "b".repeat(98)));
    let (a, b) = names(Some(&first), Some(&last)).unwrap();
    assert_eq!(a, &first[..100]);
    assert_eq!(a.last(), Some(&0xd83d));
    assert_eq!(b, last);
}

#[test]
fn lone_surrogates_survive_at_both_ends() {
    let (a, b) = names(Some(&[32, 0xd800, 32]), Some(&[0xdc00, 0x20, 0xdfff])).unwrap();
    assert_eq!(a, [0xd800]);
    assert_eq!(b, [0xdc00, 0x20, 0xdfff]);
}

#[test]
fn input_requires_json_then_names() {
    for has_names in [false, true] {
        assert_eq!(
            to_value(input(false, has_names)).unwrap(),
            json!({"action":"reject","status":400,"body":{"error":"Invalid JSON body"}})
        );
    }
    assert_eq!(
        to_value(input(true, false)).unwrap(),
        json!({"action":"reject","status":400,"body":{"error":"firstName is required"}})
    );
    assert_eq!(
        to_value(input(true, true)).unwrap(),
        json!({"action":"session"})
    );
}

#[test]
fn session_error_precedes_authorization() {
    for present in [false, true] {
        for panel in [false, true] {
            assert_eq!(
                to_value(session(true, present, panel)).unwrap(),
                json!({"action":"reject","status":500,"body":{"error":"Session error"}})
            );
        }
    }
}

#[test]
fn only_panel_sessions_can_update() {
    for (present, panel) in [(false, false), (false, true), (true, false)] {
        assert_eq!(
            to_value(session(false, present, panel)).unwrap(),
            json!({"action":"reject","status":401,"body":{"error":"Unauthorized"}})
        );
    }
    assert_eq!(
        to_value(session(false, true, true)).unwrap(),
        json!({"action":"update","body":{"status":"OK"}})
    );
}
