use superadmin::website::{fallback, visible_text};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn skips_blocks_by_prefix_and_exact_closer() {
    let html = "a<scripture>hidden</script >more</script><style>x</style>b<script>c";
    assert_eq!(visible_text(&units(html)), b"a\0b\0");
}

#[test]
fn joins_across_tags_without_replacing_code_units() {
    let mut html = vec![0xd800];
    html.extend(units("<b></b>\0x<unfinished"));
    assert_eq!(visible_text(&html), [0, 216, 0, 0, 120, 0]);
}

#[test]
fn counts_repeated_substrings_at_exactly_half() {
    let check = fallback(&units("abc abc def ghi"), &units("zabcd"));
    assert_eq!((check.id, check.label), ("website", "Website"));
    assert_eq!(check.status, "pass");
    assert_eq!(
        check.detail,
        "Live, and the page mentions the business name."
    );
}

#[test]
fn only_long_ascii_runs_vote() {
    for name in ["", "ab 12", "abcédef-123"] {
        let check = fallback(&units(name), &units("abc"));
        assert_eq!(check.status, "warn");
        assert_eq!(
            check.detail,
            "Live, but the page does not clearly mention the business name."
        );
    }
    assert_eq!(
        fallback(&units("ab\u{feff}123"), &units("123")).status,
        "pass"
    );
}
