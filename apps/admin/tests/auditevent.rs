use superadmin::auditevent::{LIMIT, RESOLVERS, history, present, valid};

#[test]
fn newest_first() {
    assert_eq!(LIMIT, 250);
    for (end, expected) in [
        (250., (true, 249)),
        (1., (true, 0)),
        (0., (false, 0)),
        (-0.9, (false, 0)),
        (-1.9, (true, 299)),
        (-301., (false, 0)),
        (f64::NAN, (false, 0)),
        (f64::INFINITY, (true, 300)),
        (f64::NEG_INFINITY, (false, 0)),
    ] {
        assert_eq!(history(300, end), expected);
    }
    assert_eq!(history(0, 2.), (true, 0));
}

#[test]
fn validation_order() {
    let reads = [
        ("id", "string"),
        ("action", "string"),
        ("action", "known"),
        ("actorId", "string"),
        ("actorEmail", "string"),
        ("targetType", "string"),
        ("targetType", "known"),
        ("targetId", "string"),
        ("at", "number"),
    ];
    for stop in 0..=reads.len() {
        let mut n = 0;
        let result = valid("object", |key, check| {
            assert_eq!((key, check), reads[n]);
            n += 1;
            Ok::<_, ()>(n <= stop)
        });
        assert_eq!(result, Ok(stop == reads.len()));
        assert_eq!(n, (stop + 1).min(reads.len()));
    }
    assert_eq!(valid("null", |_, _| Err(())), Ok(false));
    assert_eq!(valid("object", |_, _| Err("read")), Err("read"));
}

#[test]
fn historical_labels() {
    let resolve = |action: &str| RESOLVERS.iter().find(|r| r.0 == action).map(|r| r.1);
    assert_eq!(resolve("contact.status_change"), Some("contact"));
    assert_eq!(resolve("privacy.request_update"), Some("status"));
    for suffix in [
        "request_create",
        "subject_export",
        "subject_erase_authorize",
        "subject_erase",
    ] {
        assert_eq!(resolve(&format!("privacy.{suffix}")), Some("request"));
    }
    assert_eq!(resolve("privacy.other"), None);
}

#[test]
fn presentation_order() {
    for (describe, found, expected) in [
        (true, false, "label action prefix trim targetId resolve raw"),
        (true, true, "label prefix trim resolve"),
        (false, false, "trim targetId resolve raw"),
        (false, true, "trim resolve"),
    ] {
        let mut steps = Vec::new();
        present(describe, |step| {
            steps.push(step.to_owned());
            Ok::<_, ()>(found)
        })
        .unwrap();
        assert_eq!(steps.join(" "), expected);
    }
    assert_eq!(present(true, |_| Err("label")), Err("label"));
}
