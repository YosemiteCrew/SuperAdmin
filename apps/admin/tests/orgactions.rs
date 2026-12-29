use superadmin::orgactions::{DETAIL, NOTE, TARGET, status, validate_note};

#[test]
fn transitions_read_one_flag_and_skip_exact_matches() {
    for (intent, field, value, event) in [
        ("verify", "isVerified", true, "org.verify"),
        ("suspend", "isActive", false, "org.suspend"),
        ("reactivate", "isActive", true, "org.reactivate"),
    ] {
        for current in [None, Some(true), Some(false)] {
            for env in ["production", "development"] {
                let mut reads = vec![];
                let plan = status(intent, env, "production", |key| {
                    reads.push(key.to_owned());
                    Ok::<_, ()>(current)
                })
                .unwrap()
                .unwrap();
                assert_eq!(reads, [field]);
                let patch = (current != Some(value)).then(|| serde_json::json!({(field):value}));
                assert_eq!(plan.patch, patch);
                assert_eq!(plan.action, event);
                assert_eq!(plan.target_type, "organization");
                assert_eq!(plan.include_environment, env == "development");
                assert_eq!(
                    plan.views,
                    [
                        "/organizations",
                        "/organizations/",
                        "/approvals",
                        "/dashboard"
                    ]
                );
            }
        }
    }
    assert!(
        status::<()>("other", "", "", |_| panic!())
            .unwrap()
            .is_none()
    );
    assert_eq!(
        status("verify", "", "", |_| Err("read")).err(),
        Some("read")
    );
}

#[test]
fn note_checks_blank_before_raw_length() {
    let spaces: Vec<_> = "\u{feff} \t\u{a0}\u{2029}".encode_utf16().collect();
    let id = [0xd800];
    assert_eq!(validate_note(&spaces, &[], 1).unwrap_err(), "Missing org");
    assert_eq!(validate_note(&id, &spaces, 1).unwrap_err(), "Note is empty");
    for text in [[0x85], [0xdfff]] {
        assert_eq!(validate_note(&id, &text, 1), Ok(()));
    }
    let pair = [0xd83d, 0xde00];
    assert_eq!(validate_note(&id, &pair, 2), Ok(()));
    for text in [pair, [32, 65]] {
        assert_eq!(
            validate_note(&id, &text, 1).unwrap_err(),
            "Note too long (max 1 characters)"
        );
    }
    assert_eq!(
        (NOTE, TARGET, DETAIL),
        ("org.note_add", "organization", "/organizations/")
    );
}

#[test]
fn the_note_length_includes_both_units_of_a_surrogate_pair() {
    let max = superadmin::orgnotes::LIMITS.characters;
    let org = [u16::from(b'x')];
    let mut content = "🐾".repeat(1_000).encode_utf16().collect::<Vec<_>>();
    assert_eq!(validate_note(&org, &content, max), Ok(()));
    content.push(32);
    assert_eq!(
        validate_note(&org, &content, max).unwrap_err(),
        "Note too long (max 2000 characters)"
    );
}
