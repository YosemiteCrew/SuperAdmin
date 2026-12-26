use superadmin::auditviews::{MISSING, REASONS, State, banner, empty, row, wording};

#[test]
fn priority_and_reads() {
    use State::*;
    for (yes, expected, reads) in [
        ("read-failed empty", Some(Unavailable), "read-failed"),
        ("empty invalid-record", None, "read-failed empty"),
        (
            "invalid-record ok located",
            Some(Invalid),
            "read-failed empty invalid-record located",
        ),
        (
            "partial",
            Some(Broken),
            "read-failed empty invalid-record ok located",
        ),
        (
            "ok partial",
            Some(Partial),
            "read-failed empty invalid-record ok partial",
        ),
        (
            "ok",
            Some(Verified),
            "read-failed empty invalid-record ok partial",
        ),
    ] {
        let mut seen = Vec::new();
        let plan = banner(|fact| {
            seen.push(fact.to_owned());
            Ok::<_, ()>(yes.split_whitespace().any(|v| v == fact))
        })
        .unwrap();
        assert_eq!(seen.join(" "), reads);
        if let Some(view) = &plan {
            let (tone, role, title) = match expected {
                Some(Invalid | Broken) => ("broken", "alert", "Audit log integrity check failed"),
                Some(Unavailable) => ("partial", "status", "Integrity check unavailable"),
                Some(Partial) => ("partial", "status", "Audit log integrity verified"),
                _ => ("ok", "status", "Audit log integrity verified"),
            };
            assert_eq!((view.tone, view.role, view.title), (tone, role, title));
            assert_eq!(view.located, yes.contains("located"));
        }
        assert_eq!(plan.map(|v| v.state), expected);
    }
    assert_eq!(banner(|_| Err("read")), Err("read"));
}

#[test]
fn failure_details() {
    assert_eq!(
        REASONS[0],
        (
            "content-altered",
            "an entry was modified after it was recorded"
        )
    );
    assert_eq!(
        REASONS[1],
        (
            "head-unchained",
            "the newest entry carries no chain link while older entries do"
        )
    );
    assert_eq!(MISSING, "an entry is missing or out of order");
}

#[test]
fn count_agreement() {
    assert_eq!(wording(true, true), "entry predates");
    assert_eq!(wording(true, false), "entries predate");
    assert_eq!(wording(false, true), "entry forms");
    assert_eq!(wording(false, false), "entries form");
}

#[test]
fn empty_views() {
    assert_eq!(empty(true, 0.), Some("No recorded activity yet."));
    assert_eq!(empty(false, 0.), Some("No activity matches these filters."));
    for size in [1., -1., f64::NAN] {
        assert_eq!(empty(true, size), None);
    }
}

#[test]
fn row_modes() {
    for timeline in [true, false] {
        for target in [true, false] {
            for (level, expected, badge) in [
                (None, Some("info"), false),
                (Some("info"), Some("info"), false),
                (Some("warning"), Some("warning"), true),
                (Some("danger"), Some("danger"), true),
                (Some("other"), None, false),
            ] {
                let view = row(level, timeline, target);
                assert_eq!(view.describe, timeline && target);
                assert_eq!(view.severity, expected);
                assert_eq!(view.badge, badge);
            }
        }
    }
}
