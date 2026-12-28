use superadmin::auditviews::{
    Attribute, Fragment, History, MISSING, REASONS, State, banner, detail, empty, entries, entry,
    history, integrity, row, wording,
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

#[test]
fn empty_entries_honor_custom_messages_without_reading_rows() {
    use Attribute::{Field, Text};
    for (timeline, default) in [
        (true, "No recorded activity yet."),
        (false, "No activity matches these filters."),
    ] {
        for custom in [false, true] {
            let expected = if custom {
                Field("message")
            } else {
                Text(default)
            };
            let mut count = 0;
            entries(
                timeline,
                0.0,
                custom,
                &mut |tag, attrs, children: Vec<()>| {
                    count += 1;
                    assert_eq!(tag, "div");
                    assert!(children.is_empty());
                    let Some(("children", value)) = attrs.last() else {
                        panic!("missing message")
                    };
                    assert_eq!(value, &expected);
                    Ok::<_, ()>(())
                },
            )
            .unwrap();
            assert_eq!(count, 1);
        }
    }
}

#[test]
fn entries_keep_the_four_column_order_and_one_set_of_rows() {
    use Attribute::{Field, Text};
    for timeline in [true, false] {
        let mut headers = vec![];
        let mut bodies = vec![];
        let parent = entries(
            timeline,
            1.0,
            true,
            &mut |tag, attrs, children: Vec<&'static str>| {
                if tag == "th" {
                    let ("children", Text(word)) = attrs[1] else {
                        panic!("missing heading")
                    };
                    headers.push(word.to_owned());
                }
                if tag == "table" {
                    assert_eq!(children, ["thead", "tbody"]);
                }
                if attrs.contains(&("children", Field("rows"))) {
                    bodies.push(tag);
                }
                Ok::<_, ()>(tag)
            },
        )
        .unwrap();
        assert_eq!(parent, if timeline { "ul" } else { "section" });
        assert_eq!(bodies, if timeline { ["ul"] } else { ["tbody"] });
        if timeline {
            assert!(headers.is_empty());
        } else {
            assert_eq!(headers, ["When", "Actor", "Action", "Target"]);
        }
    }
}

#[test]
fn event_layouts_keep_read_order_and_decorate_only_visible_badges() {
    use Attribute::{Field, Flag, Text};
    for (level, ink, badge) in [
        (None, "ink-faint", None),
        (Some("info"), "ink-faint", None),
        (Some("warning"), "--warn", Some("--warn-text")),
        (Some("danger"), "--danger", Some("--danger-text")),
        (Some("other"), "undefined", None),
    ] {
        for (timeline, show) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut fields = vec![];
            let mut hidden = vec![];
            let mut prefix = 0;
            let outer = entry(
                level,
                timeline,
                show,
                &mut |tag, attrs, children: Vec<&'static str>| {
                    if attrs.contains(&("className", Text("sr-only"))) {
                        assert_eq!(children, ["Text", "Text"]);
                        prefix += 1;
                    }
                    if tag == "tr" {
                        assert_eq!(children, ["td"; 4]);
                    }
                    if tag == "li" {
                        assert_eq!(children, ["span", "div"]);
                    }
                    for (name, value) in attrs {
                        match (*name, value) {
                            (_, Field(key)) => fields.push(*key),
                            ("className", Text(class))
                                if attrs.contains(&("aria-hidden", Flag(true))) =>
                            {
                                hidden.push(class.to_string())
                            }
                            _ => {}
                        }
                    }
                    Ok::<_, ()>(tag)
                },
            )
            .unwrap();
            assert_eq!(outer, if timeline { "li" } else { "tr" });
            assert_eq!(prefix, 1);
            assert!(hidden[0].contains(ink));
            assert_eq!(hidden[0].contains("mt-1.5"), timeline);
            assert_eq!(
                hidden[0].contains("ink-faint2"),
                !timeline && ink == "ink-faint"
            );
            assert_eq!(hidden.len(), 1 + usize::from(badge.is_some()));
            if let Some(color) = badge {
                assert!(hidden[1].contains(color));
            }
            let mut expected = if timeline {
                vec![]
            } else {
                vec!["iso", "when", "actor"]
            };
            expected.extend([
                "severity",
                if timeline && show {
                    "description"
                } else {
                    "label"
                },
            ]);
            if badge.is_some() {
                expected.push("severity");
            }
            if timeline {
                expected.extend(["actor", "iso", "when"]);
            } else {
                expected.extend(["target", "kind"]);
            }
            expected.push("id");
            assert_eq!(fields, expected);
        }
    }
}

#[test]
fn entry_and_container_errors_stop_all_later_reads() {
    for timeline in [false, true] {
        for container in [false, true] {
            let attempt = |stop| {
                let mut visits = 0;
                let mut fail =
                    |tag: &'static str, _: &[(&'static str, Attribute<'_>)], _: Vec<()>| {
                        visits += 1;
                        if visits == stop {
                            Err((stop, tag))
                        } else {
                            Ok(())
                        }
                    };
                let result = if container {
                    entries(timeline, 10.0, false, &mut fail)
                } else {
                    entry(Some("danger"), timeline, true, &mut fail)
                };
                (visits, result)
            };
            let (size, done) = attempt(0);
            assert!(done.is_ok() && size > 0);
            for stop in 1..=size {
                let (visits, status) = attempt(stop);
                assert_eq!(visits, stop);
                assert_eq!(status.unwrap_err().0, stop);
            }
        }
    }
}

#[test]
fn broken_details_only_identify_the_affected_entry_when_known() {
    use Fragment::{Literal, Value};
    for (facts, message) in [
        (
            "read-failed",
            "The audit log could not be read to verify its hash chain.",
        ),
        (
            "invalid-record",
            "A stored entry is not a well-formed audit record, so the log could not be verified.",
        ),
        (
            "invalid-record located",
            "A stored entry (entry A) is not a well-formed audit record, so the log could not be verified.",
        ),
        ("", "The hash chain broke: reason."),
        ("located", "The hash chain broke at entry A: reason."),
    ] {
        let view = integrity_status(facts);
        let line: String = detail(&view)
            .into_iter()
            .map(|part| match part {
                Literal(s) => s,
                Value("entry") => "A",
                Value("reason") => "reason",
                _ => panic!("unexpected field: {part:?}"),
            })
            .collect();
        let suffix = if facts == "read-failed" {
            ""
        } else {
            " The log may have been tampered with."
        };
        assert_eq!(line, format!("{message}{suffix}"));
    }
}

fn integrity_status(facts: &str) -> superadmin::auditviews::Banner {
    banner(|key| Ok::<_, ()>(facts.split_whitespace().any(|v| v == key)))
        .unwrap()
        .unwrap()
}

#[test]
fn complete_and_partial_summaries_keep_their_own_counts() {
    use Fragment::*;
    assert_eq!(
        detail(&integrity_status("ok")),
        [
            Literal("All "),
            Value("total"),
            Literal(" "),
            Agreement,
            Literal(" an intact hash chain."),
        ]
    );
    assert_eq!(
        detail(&integrity_status("ok partial")),
        [
            Value("length"),
            Literal(" of "),
            Value("total"),
            Literal(" entries verified; "),
            Older,
            Literal(" older "),
            Agreement,
            Literal(" tamper-evidence."),
        ]
    );
}

#[test]
fn integrity_announces_the_summary_and_hides_the_decorative_marker() {
    use Attribute::{Field, Flag, Text};
    for (facts, palette, marker, role) in [
        ("ok", "avatar-green", "bg-[var(--success)]", "status"),
        ("ok partial", "warn", "bg-[var(--warn)]", "status"),
        ("read-failed", "warn", "bg-[var(--warn)]", "status"),
        ("invalid-record", "danger", "bg-[var(--danger)]", "alert"),
        ("located", "danger", "bg-[var(--danger)]", "alert"),
    ] {
        let view = integrity_status(facts);
        let mut calls = 0;
        let root = integrity(&view, &mut |tag, attrs, children: Vec<usize>| {
            calls += 1;
            let value = |field| {
                attrs
                    .iter()
                    .find(|(k, _)| *k == field)
                    .map(|(_, v)| v)
                    .unwrap()
            };
            assert_eq!(tag, if calls == 5 { "div" } else { "span" });
            if calls <= 3 {
                assert!(children.is_empty());
            }
            match calls {
                1 => {
                    assert_eq!(*value("aria-hidden"), Flag(true));
                    assert!(matches!(value("className"), Text(s) if s.ends_with(marker)));
                }
                2 => {
                    assert_eq!(*value("children"), Text(view.title));
                    assert_eq!(*value("className"), Text("font-medium"));
                }
                3 => assert_eq!(attrs, &[("children", Field("detail"))]),
                4 => assert_eq!(children, [2, 3]),
                5 => {
                    assert_eq!(children, [1, 4]);
                    assert_eq!(*value("role"), Text(role));
                    assert!(matches!(value("className"), Text(s) if s.contains(palette)));
                }
                _ => panic!("unexpected element"),
            }
            Ok::<_, ()>(calls)
        })
        .unwrap();
        assert_eq!(root, 5);
    }
}

#[test]
fn integrity_stops_at_each_failed_element() {
    let view = integrity_status("ok");
    for failed in 1..=5 {
        let mut seen = 0;
        let result = integrity(&view, &mut |_, _, _: Vec<()>| {
            seen += 1;
            if seen == failed { Err(seen) } else { Ok(()) }
        });
        assert_eq!(result, Err(failed));
        assert_eq!(seen, failed);
    }
}
