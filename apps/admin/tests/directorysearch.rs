use superadmin::directorysearch::{Field, Kind, LIMIT, ORDER, TENANT, query_range};

#[test]
fn query_uses_javascript_spaces_and_utf16_offsets() {
    let units = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    for s in ["", "\u{feff}\u{a0}", "\u{2028}x\r"] {
        assert_eq!(query_range(&units(s)), None);
    }
    assert_eq!(query_range(&units(" \u{85}x\t")), Some(1..3));
    assert_eq!(query_range(&units(" 🦉 ")), Some(1..3));
    assert_eq!(query_range(&[0xd800, 32, 0xdfff]), Some(0..3));
    let raw = units(&format!("\u{feff}{}🦉", "a".repeat(99)));
    let range = query_range(&raw).unwrap();
    assert_eq!(range, 1..101);
    assert_eq!(raw[range].last(), Some(&0xd83e));
}

#[test]
fn request_and_result_order() {
    assert_eq!(TENANT, "public");
    assert_eq!(LIMIT, 5);
    assert_eq!(ORDER, ["users", "organizations"]);
}

#[test]
fn projection_reads_id_again_for_the_link() {
    for (kind, tag, title, prefix) in [
        (Kind::User, "user", Field::FirstEmail, "/users/"),
        (
            Kind::Organization,
            "organization",
            Field::Name,
            "/organizations/",
        ),
    ] {
        let mut reads = vec![];
        let hit = kind
            .project(|field| {
                reads.push(field);
                Ok::<_, ()>(reads.len())
            })
            .unwrap();
        assert_eq!(reads, [Field::Id, title, Field::Href(prefix)]);
        assert_eq!((hit.id, hit.kind, hit.title, hit.href), (1, tag, 2, 3));
        let failed = kind.project(|field| match field {
            Field::Href(_) => Err("late"),
            _ => Ok(()),
        });
        assert_eq!(failed.err(), Some("late"));
    }
}
