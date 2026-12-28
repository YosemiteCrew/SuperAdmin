use superadmin::auditviews::{
    Attribute, History, MISSING, REASONS, State, banner, empty, history, row, wording,
};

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

fn history_state() -> History {
    History {
        page: 2.0,
        total_pages: 3.0,
        total: 62.0,
        requested: 9.0,
        has_events: true,
        unavailable: false,
        severities: ["low".into(), "middle".into(), "high".into()],
    }
}

#[test]
fn filters_keep_action_order_and_original_query_values() {
    use Attribute::{Field, Text};
    let mut options = vec![];
    let mut fields = vec![];
    history(history_state(), |tag, props, _: Vec<()>| {
        if tag == "option" {
            let value = |name| {
                props
                    .iter()
                    .find_map(|&(key, ref attr)| match attr {
                        Text(s) if key == name => Some(s.to_string()),
                        _ => None,
                    })
                    .unwrap()
            };
            options.push((value("value"), value("children")));
        }
        if tag == "input" {
            let search = props.contains(&("name", Text("q")));
            assert!(props.contains(&("type", Text(if search { "search" } else { "date" }))));
            assert_eq!(
                props.contains(&("placeholder", Text("Search actor or target"))),
                search
            );
        }
        if matches!(tag, "input" | "select") {
            for (key, attr) in props {
                if let ("defaultValue", Field(field)) = (*key, attr) {
                    fields.push(*field);
                }
            }
        }
        Ok::<(), ()>(())
    })
    .unwrap();
    let expected = std::iter::once(("all", "All actions")).chain(
        superadmin::audit::labels::ACTIONS
            .iter()
            .map(|&(key, label, _)| (key, label)),
    );
    assert!(
        options
            .iter()
            .map(|(key, label)| (key.as_str(), label.as_str()))
            .eq(expected)
    );
    assert_eq!(fields, ["action", "search", "from", "to"]);
}

#[test]
fn navigation_uses_the_bounded_page_while_retry_uses_the_request() {
    use Attribute::{Destination, Flag, Text};
    for (page, previous, next) in [
        (1.0, None, Some(2.0)),
        (2.0, Some(1.0), Some(3.0)),
        (3.0, Some(2.0), None),
    ] {
        let mut urls = vec![];
        history(
            History {
                page,
                ..history_state()
            },
            |tag, props, _: Vec<()>| {
                if tag == "Link" {
                    let ("href", Destination(index)) = &props[0] else {
                        panic!("missing href")
                    };
                    urls.push(*index);
                }
                if tag == "Export" {
                    assert!(props.contains(&("disabled", Flag(false))));
                }
                Ok::<(), ()>(())
            },
        )
        .unwrap();
        assert!(urls.into_iter().eq(previous.into_iter().chain(next)));
    }
    let mut tags = vec![];
    history(
        History {
            unavailable: true,
            total: 0.0,
            page: 1.0,
            total_pages: 1.0,
            ..history_state()
        },
        |tag, props, _: Vec<()>| {
            match tag {
                "Export" => assert!(props.contains(&("disabled", Flag(true)))),
                "a" => assert!(props.contains(&("href", Destination(9.0)))),
                "Table" | "nav" | "Link" => panic!("unavailable history must only offer a retry"),
                "div" if props.contains(&("role", Text("alert"))) => tags.push("alert"),
                _ => return Ok::<(), ()>(()),
            }
            tags.push(tag);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(tags, ["Export", "a", "alert", "div"]);
}

#[test]
fn a_failed_render_stops_at_the_failing_element() {
    for unavailable in [false, true] {
        let render = |stop| {
            let mut visits = 0;
            let result = history(
                History {
                    unavailable,
                    ..history_state()
                },
                |tag, _, _: Vec<()>| {
                    visits += 1;
                    if visits == stop {
                        Err((visits, tag))
                    } else {
                        Ok(())
                    }
                },
            );
            (visits, result)
        };
        let (size, complete) = render(0);
        assert!(complete.is_ok());
        assert!(size > superadmin::audit::labels::ACTIONS.len());
        for stop in 1..=size {
            let (visits, result) = render(stop);
            assert_eq!(visits, stop);
            assert_eq!(result.unwrap_err().0, stop);
        }
    }
}

#[test]
fn empty_history_distinguishes_no_recorded_actions_from_no_match() {
    use Attribute::{Field, Text};
    for (has_events, expected) in [
        (true, "No activity matches these filters."),
        (false, "No super-admin actions have been recorded yet."),
    ] {
        let mut tables = 0;
        history(
            History {
                page: 1.0,
                total_pages: 1.0,
                total: 0.0,
                has_events,
                ..history_state()
            },
            |tag, props, _: Vec<()>| {
                match tag {
                    "Table" => {
                        tables += 1;
                        assert!(props.contains(&("events", Field("events"))));
                        assert!(props.contains(&("emptyMessage", Text(expected))));
                    }
                    "a" | "nav" | "Link" => panic!("No pages or retries for an empty result"),
                    _ => {}
                }
                Ok::<(), ()>(())
            },
        )
        .unwrap();
        assert_eq!(tables, 1);
    }
}
