use superadmin::compose::{HISTORY_LIMIT, draft, merge, recipient_error};

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn validates_in_form_order_and_requires_an_exact_audience() {
    let subject = units("a🌲");
    let body = units("🌲🌲🌲🌲🌲");
    assert_eq!(
        draft(&units("  🌲 "), &[], "").unwrap_err(),
        "Subject must be at least 3 characters."
    );
    assert_eq!(
        draft(&subject, &units("123456789 "), "").unwrap_err(),
        "Body must be at least 10 characters."
    );
    for invalid in ["", "ALL", " admins", "all ", "everyone"] {
        assert_eq!(
            draft(&subject, &body, invalid).unwrap_err(),
            "Invalid audience selection."
        );
    }
    for valid in ["admins", "all"] {
        let d = draft(&subject, &body, valid).unwrap();
        assert_eq!((d.subject, d.body, d.preview_end), (0..3, 0..10, 10));
    }
}

#[test]
fn preserves_js_whitespace_and_slices_at_utf16_boundaries() {
    let subject = units("\u{feff}a\u{85}b\t");
    let body = units(&format!("\u{3000}{}🌲end\n", "x".repeat(119)));
    let d = draft(&subject, &body, "all").unwrap();
    assert_eq!(&subject[d.subject], units("a\u{85}b"));
    assert_eq!(d.body, 1..125);
    assert_eq!(d.preview_end, 121);
    assert_eq!(body[d.preview_end - 1], 0xd83c);
}

#[test]
fn distinguishes_directory_failure_from_empty_and_populated_lists() {
    assert_eq!(
        recipient_error(None),
        Some("Failed to fetch recipient list.")
    );
    assert_eq!(
        recipient_error(Some(0)),
        Some("No recipients found for the selected audience.")
    );
    assert_eq!(recipient_error(Some(1)), None);
}

#[test]
fn durable_entries_replace_legacy_values_without_reordering_equal_keys() {
    let rows = [
        (units("a"), 1),
        (units("b"), 2),
        (units("a"), 3),
        (vec![0xd800], 4),
        (vec![0xd801], 5),
        (units("b"), 6),
    ];
    assert_eq!(merge(rows), [3, 6, 4, 5]);
    assert_eq!(HISTORY_LIMIT, 50);
}
