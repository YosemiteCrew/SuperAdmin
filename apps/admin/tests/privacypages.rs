use superadmin::privacypages::{
    Deadline, STATS, can_erase, consent, deadline, empty_section, newsletter, tone,
};

#[test]
fn stat_order_and_tones_distinguish_positive_overdue_counts() {
    assert_eq!(
        STATS,
        [("total", "Total"), ("open", "Open"), ("overdue", "Overdue")]
    );
    assert_eq!(tone("total", 2.0), None);
    assert_eq!(tone("open", 2.0), Some("blue"));
    for n in [-1.0, 0.0, f64::NAN] {
        assert_eq!(tone("overdue", n), Some("neutral"));
    }
    assert_eq!(tone("overdue", 1.0), Some("danger"));
}

#[test]
fn only_the_exact_request_type_offers_erasure() {
    for kind in [
        None,
        Some("access"),
        Some("erasure "),
        Some("Erasure"),
        Some("objection"),
        Some("rectification"),
    ] {
        assert!(!can_erase(kind));
    }
    assert!(can_erase(Some("erasure")));
}

#[test]
fn empty_history_keeps_the_list_while_empty_consent_has_a_message() {
    assert_eq!(
        empty_section("lead", true, None),
        Some("this address is not a marketing lead")
    );
    assert_eq!(empty_section("lead", false, None), None);
    assert_eq!(
        empty_section("consent", false, Some(0.0)),
        Some("no consent decisions are linked to this address")
    );
    assert_eq!(empty_section("consent", false, Some(1.0)), None);
    assert_eq!(empty_section("dataRequests", false, Some(0.0)), None);
}

#[test]
fn newsletter_labels_distinguish_opt_in() {
    assert_eq!(newsletter(true), "Subscribed");
    assert_eq!(newsletter(false), "Not subscribed");
}

#[test]
fn consent_labels_keep_their_corresponding_colors() {
    assert_eq!(
        consent(true),
        ("granted", "text-[color:var(--avatar-green-ink)]")
    );
    assert_eq!(
        consent(false),
        ("withdrawn", "text-[color:var(--danger-text)]")
    );
}

#[test]
fn closed_or_unknown_requests_do_not_read_a_date() {
    for status in [
        None,
        Some("fulfilled"),
        Some("rejected"),
        Some("received "),
        Some("other"),
    ] {
        assert_eq!(
            deadline(status, 1.0, || -> Result<f64, ()> {
                panic!("closed request")
            }),
            Ok(None)
        );
    }
}

#[test]
fn partial_days_count_on_both_sides_of_the_deadline() {
    let now = 1_783_166_400_000.0;
    let day = 86_400_000.0;
    for (offset, days, tone) in [
        (-day - 1.0, 2.0, "overdue"),
        (-day, 1.0, "overdue"),
        (-1.0, 1.0, "overdue"),
        (0.0, 0.0, "soon"),
        (1.0, 1.0, "soon"),
        (day, 1.0, "soon"),
        (day + 1.0, 2.0, "soon"),
        (7.0 * day - 1.0, 7.0, "soon"),
        (7.0 * day, 7.0, "soon"),
        (7.0 * day + 1.0, 8.0, "later"),
    ] {
        for status in ["received", "in_progress"] {
            assert_eq!(
                deadline(Some(status), now, || Ok::<_, ()>(now + offset)),
                Ok(Some(Deadline { days, tone })),
                "{status} {offset}"
            );
        }
    }
}

#[test]
fn invalid_dates_stay_indeterminate() {
    let badge = deadline(Some("received"), 0.0, || Ok::<_, ()>(f64::NAN))
        .unwrap()
        .unwrap();
    assert!(badge.days.is_nan());
    assert_eq!(badge.tone, "later");
}

#[test]
fn duration_is_read_before_overdue_state_and_date_errors_propagate() {
    for (input, expected) in [
        (
            [Ok(-1.0), Ok(1.0)],
            Ok(Some(Deadline {
                days: -1.0,
                tone: "soon",
            })),
        ),
        (
            [Ok(1.0), Ok(-1.0)],
            Ok(Some(Deadline {
                days: 1.0,
                tone: "overdue",
            })),
        ),
        ([Err("duration"), Err("state")], Err("duration")),
        ([Ok(0.0), Err("state")], Err("state")),
    ] {
        let mut reads = input.into_iter();
        assert_eq!(
            deadline(Some("received"), 0.0, || reads.next().unwrap()),
            expected
        );
    }
}

#[test]
fn the_register_preserves_the_summary_and_places_the_request_list_last() {
    use serde_json::{Value, json};
    for (count, danger) in [(0, false), (1, true)] {
        let view = superadmin::privacypages::register(
            [json!("12"), json!("3"), json!(count.to_string())],
            f64::from(count),
            json!("list"),
            |tag, props, children: Vec<Value>| Ok::<_, ()>(json!([tag, props, children])),
        )
        .unwrap();
        assert_eq!(view[0], "div");
        let body = view[2].as_array().unwrap();
        assert_eq!(body.len(), 3);
        assert_eq!(body[0][0], "header");
        let heading = &body[0][2];
        assert_eq!(heading[0][0], "h1");
        assert_eq!(heading[0][1]["children"], "Data requests");
        assert_eq!(heading[1][0], "p");
        assert_eq!(
            heading[1][1]["children"],
            "Track GDPR data-subject requests (access, erasure, rectification, objection) against the one-month statutory response deadline."
        );
        assert_eq!(body[1][0], "section");
        let cards = body[1][2].as_array().unwrap();
        assert_eq!(cards.len(), 3);
        for (i, (label, value)) in [
            ("Total", "12"),
            ("Open", "3"),
            ("Overdue", if danger { "1" } else { "0" }),
        ]
        .into_iter()
        .enumerate()
        {
            let card = &cards[i];
            assert_eq!(card[0], "div");
            let parts = card[2].as_array().unwrap();
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[0][1]["children"], label);
            assert_eq!(parts[1][2], json!([value]));
            for item in [card, &parts[0], &parts[1]] {
                assert_eq!(
                    item[1]["className"].as_str().unwrap().contains("--danger-"),
                    i == 2 && danger
                );
            }
            assert_eq!(
                parts[1][1]["className"]
                    .as_str()
                    .unwrap()
                    .contains("--blue-text"),
                i == 1
            );
        }
        assert_eq!(body[2], "list");
    }
}

#[test]
fn a_failed_statistic_or_container_stops_the_register_at_that_element() {
    let order = [
        "h1", "p", "header", "p", "p", "div", "p", "p", "div", "p", "p", "div", "section", "div",
    ];
    for fail_at in 0..=order.len() {
        let mut visited = Vec::new();
        let actual = superadmin::privacypages::register([(); 3], 1.0, (), |tag, _, _| {
            let at = visited.len();
            visited.push(tag);
            if at == fail_at { Err(at) } else { Ok(()) }
        });
        assert_eq!(
            actual,
            if fail_at == order.len() {
                Ok(())
            } else {
                Err(fail_at)
            }
        );
        assert_eq!(visited, &order[..order.len().min(fail_at + 1)]);
    }
}

fn subject_record(count: Option<&'static str>) -> superadmin::privacypages::Record<&'static str> {
    superadmin::privacypages::Record {
        back: "queue",
        email: "alias@example.test",
        description: vec!["received", "today"],
        controls: ["download", "erase"],
        lead: "contact",
        consent: (count, "consent"),
        requests: (Some("7"), "requests"),
    }
}

#[test]
fn the_subject_sections_keep_counts_next_to_the_correct_record() {
    for count in [None, Some("0"), Some("4")] {
        let mut elements = Vec::new();
        superadmin::privacypages::record(subject_record(count), |tag, props, children| {
            elements.push((tag, props, children));
            Ok::<_, ()>(tag)
        })
        .unwrap();
        let top = &elements[0..6];
        assert_eq!(top[0].2, ["queue"]);
        assert_eq!(top[1].0, "h1");
        assert_eq!(top[1].2, ["alias@example.test"]);
        assert_eq!(top[2].2, ["received", "today"]);
        assert_eq!(top[3].2, ["h1", "p"]);
        assert_eq!(top[4].2, ["download", "erase"]);
        assert_eq!(top[5].2, ["div", "div"]);
        let mut body = elements[6..].iter();
        for (name, amount, slot) in [
            ("Marketing lead and contact submissions", None, "contact"),
            ("Consent ledger", count, "consent"),
            ("Rights requests from this address", Some("7"), "requests"),
        ] {
            let head = body.next().unwrap();
            assert_eq!(head.0, "h2");
            assert_eq!(head.1["children"], name);
            let mut labels = vec!["h2"];
            if let Some(value) = amount {
                let badge = body.next().unwrap();
                assert_eq!(badge.0, "span");
                assert_eq!(badge.2, [value]);
                assert_eq!(
                    badge.1["className"],
                    "text-xs text-[color:var(--ink-muted)] break-words"
                );
                labels.push("span");
            }
            assert_eq!(body.next().unwrap().2, labels);
            assert_eq!(body.next().unwrap().2, [slot]);
            assert_eq!(body.next().unwrap().2, ["header", "div"]);
        }
        let (tag, props, children) = body.next().unwrap();
        assert_eq!(*tag, "div");
        assert_eq!(
            children,
            &["div", "header", "section", "section", "section"]
        );
        assert!(
            props["className"]
                .as_str()
                .unwrap()
                .split_whitespace()
                .any(|class| class == "[overflow-wrap:anywhere]")
        );
        assert_eq!(body.next(), None);
    }
}

#[test]
fn a_failed_record_element_does_not_render_a_partial_page() {
    for (count, len) in [(None, 20), (Some("0"), 21)] {
        for stop in 0..=len {
            let mut seen = 0;
            let result = superadmin::privacypages::record(subject_record(count), |tag, _, _| {
                let i = seen;
                seen += 1;
                if i == stop { Err(i) } else { Ok(tag) }
            });
            assert_eq!(seen, (stop + 1).min(len));
            assert_eq!(result, if stop == len { Ok("div") } else { Err(stop) });
        }
    }
}

fn past_requests() -> Vec<superadmin::privacypages::RightsRequest<&'static str>> {
    [
        ("first", false, None),
        ("next", true, Some("Details")),
        ("last", false, Some("Other")),
    ]
    .into_iter()
    .map(
        |(id, current, notes)| superadmin::privacypages::RightsRequest {
            id,
            summary: [
                "Monday", " · ", "Access", " ·", " ", "Open", " · due ", "Friday",
            ],
            current,
            notes,
        },
    )
    .collect()
}

#[test]
fn past_requests_keep_their_keys_and_notes_next_to_the_selected_row() {
    let mut rendered = Vec::new();
    let result =
        superadmin::privacypages::rights_history(past_requests(), |tag, props, key, children| {
            rendered.push((tag, props, key, children));
            Ok::<_, ()>(key.unwrap_or(tag))
        });
    assert_eq!(result, Ok("ul"));
    assert_eq!(rendered.len(), 7);
    let summary = [
        "Monday", " · ", "Access", " ·", " ", "Open", " · due ", "Friday",
    ];
    for (pos, id) in [(0, "first"), (3, "next"), (5, "last")] {
        assert_eq!(rendered[pos].0, "li");
        assert_eq!(rendered[pos].2, Some(id));
        assert_eq!(rendered[pos].3[..8], summary);
    }
    assert_eq!(rendered[0].3.len(), 8);
    assert_eq!(rendered[1].0, "span");
    assert_eq!(rendered[1].1["children"], "(this request)");
    assert_eq!(rendered[2].3, ["Details"]);
    assert_eq!(rendered[3].3[8..], ["span", "p"]);
    assert_eq!(rendered[4].3, ["Other"]);
    assert_eq!(rendered[5].3[8..], ["p"]);
    assert_eq!(rendered[6].3, ["first", "next", "last"]);
    assert_eq!(rendered[6].1["className"], "space-y-2");
}

#[test]
fn request_history_propagates_each_failed_element_including_the_empty_list() {
    for size in [0, 3] {
        let total = if size == 0 { 1 } else { 7 };
        for stop in 0..=total {
            let mut rows = past_requests();
            rows.truncate(size);
            let mut visits = 0;
            let output = superadmin::privacypages::rights_history(rows, |tag, _, _, children| {
                let position = visits;
                visits += 1;
                if tag == "ul" {
                    assert_eq!(children.len(), size)
                }
                if position == stop { Err(stop) } else { Ok(tag) }
            });
            assert_eq!(visits, (stop + 1).min(total));
            assert_eq!(output, if stop < total { Err(stop) } else { Ok("ul") });
        }
    }
}

fn receipts() -> Vec<superadmin::privacypages::ConsentReceipt<&'static str>> {
    use superadmin::privacypages::{ConsentEvent, ConsentReceipt};
    let event = |key, when, accepted, policy| ConsentEvent {
        key,
        when,
        category: "research",
        decision: consent(accepted),
        source: "form",
        policy,
    };
    vec![
        ConsentReceipt {
            id: "one",
            heading: [
                "Consent id ",
                "a",
                " · first seen ",
                "day one",
                " · linked account 42",
            ],
            events: vec![
                event("one-0", "today", false, " · policy 4"),
                event("one-1", "yesterday", true, ""),
            ],
        },
        ConsentReceipt {
            id: "two",
            heading: ["Consent id ", "b", " · first seen ", "day two", ""],
            events: Vec::new(),
        },
    ]
}

#[test]
fn the_ledger_keeps_each_decision_and_its_policy_inside_its_receipt() {
    let mut elements = Vec::new();
    let result = superadmin::privacypages::consent_ledger(
        receipts(),
        " · ",
        |tag, props, key, children| {
            elements.push((tag, props, key, children));
            Ok::<_, ()>(key.unwrap_or(tag))
        },
    );
    assert_eq!(result, Ok("ul"));
    assert_eq!(elements.len(), 11);
    assert_eq!(
        elements[0].3,
        [
            "Consent id ",
            "a",
            " · first seen ",
            "day one",
            " · linked account 42"
        ]
    );
    assert_eq!(elements[1].0, "span");
    assert_eq!(elements[1].1["children"], "withdrawn");
    assert_eq!(
        elements[1].1["className"],
        "text-[color:var(--danger-text)]"
    );
    assert_eq!(
        elements[2].3,
        [
            "today",
            " · ",
            "research",
            " · ",
            "span",
            " · ",
            "form",
            " · policy 4"
        ]
    );
    assert_eq!(elements[3].1["children"], "granted");
    assert_eq!(
        elements[3].1["className"],
        "text-[color:var(--avatar-green-ink)]"
    );
    assert_eq!(
        elements[4].3,
        [
            "yesterday",
            " · ",
            "research",
            " · ",
            "span",
            " · ",
            "form",
            ""
        ]
    );
    assert_eq!(elements[5].3, ["one-0", "one-1"]);
    assert_eq!(elements[5].1["className"], "mt-1 space-y-1");
    assert_eq!(elements[6].3, ["p", "ul"]);
    assert_eq!(
        elements[7].3,
        ["Consent id ", "b", " · first seen ", "day two", ""]
    );
    assert!(elements[8].3.is_empty());
    assert_eq!(elements[9].3, ["p", "ul"]);
    assert_eq!(elements[10].3, ["one", "two"]);
    assert_eq!(elements[10].1["className"], "space-y-4");
}

#[test]
fn an_interrupted_ledger_stops_at_the_failed_element() {
    for stop in 0..11 {
        let mut seen = 0;
        let result =
            superadmin::privacypages::consent_ledger(receipts(), " · ", |tag, _, _, _| {
                let index = seen;
                seen += 1;
                if index == stop { Err(stop) } else { Ok(tag) }
            });
        assert_eq!(seen, stop + 1);
        assert_eq!(result, Err(stop));
    }
}

fn contact_fields() -> [(&'static str, &'static str); 7] {
    [
        ("Name", "a"),
        ("Company", "b"),
        ("Phone", "c"),
        ("First seen", "d"),
        ("Newsletter", "e"),
        ("Consent captured", "f"),
        ("Consent source", "g"),
    ]
}

fn contact_messages() -> superadmin::privacypages::Submissions<&'static str> {
    use superadmin::privacypages::{Submission, Submissions};
    Submissions::Entries(vec![
        Submission {
            id: "first",
            summary: ["day", " · ", "Closed", " · page"],
            subject: Some("Subject"),
            message: "first message",
        },
        Submission {
            id: "second",
            summary: ["hour", " · ", "New", ""],
            subject: None,
            message: "next message",
        },
    ])
}

#[test]
fn the_contact_record_pairs_all_seven_fields_and_groups_each_message_with_its_source() {
    let mut nodes = Vec::new();
    superadmin::privacypages::contact_record(
        contact_fields(),
        ["Contact submissions (", "2", ")"],
        contact_messages(),
        |tag, props, key, children| {
            nodes.push((tag, props, key, children));
            Ok::<_, ()>(key.unwrap_or(tag))
        },
    )
    .unwrap();
    assert_eq!(nodes.len(), 33);
    for ((name, value), group) in contact_fields().iter().zip(nodes[..21].as_chunks::<3>().0) {
        assert_eq!(group[0].0, "dt");
        assert_eq!(group[0].1["children"], *name);
        assert_eq!(group[1].0, "dd");
        assert_eq!(group[1].3, [*value]);
        assert_eq!(group[2].3, ["dt", "dd"]);
    }
    assert_eq!(nodes[21].3, ["div"; 7]);
    assert_eq!(nodes[22].3, ["Contact submissions (", "2", ")"]);
    assert_eq!(nodes[23].3, ["day", " · ", "Closed", " · page"]);
    assert_eq!(nodes[24].3, ["Subject"]);
    assert_eq!(nodes[25].3, ["first message"]);
    assert!(
        nodes[25].1["className"]
            .as_str()
            .unwrap()
            .contains("whitespace-pre-wrap")
    );
    assert_eq!(nodes[26].3, ["p", "p", "p"]);
    assert_eq!(nodes[27].3, ["hour", " · ", "New", ""]);
    assert_eq!(nodes[28].3, ["next message"]);
    assert_eq!(nodes[29].3, ["p", "p"]);
    assert_eq!(nodes[30].3, ["first", "second"]);
    assert_eq!(nodes[31].3, ["h3", "ul"]);
    assert_eq!(nodes[32].3, ["dl", "div"]);
}

#[test]
fn contact_submission_failures_stop_without_replacing_a_failed_list_with_an_empty_message() {
    use superadmin::privacypages::{Submissions, contact_record};
    for (count, total) in [("0", 26), ("2", 33)] {
        for stop in 0..=total {
            let submissions = if count == "0" {
                Submissions::Empty(["Nothing held: ", "empty", "."])
            } else {
                contact_messages()
            };
            let mut visits = 0;
            let result = contact_record(
                contact_fields(),
                ["Contact submissions (", count, ")"],
                submissions,
                |tag, _, _, children| {
                    let index = visits;
                    visits += 1;
                    if count == "0" && index == 23 {
                        assert_eq!(tag, "p");
                        assert_eq!(children, ["Nothing held: ", "empty", "."]);
                    }
                    if index == stop { Err(stop) } else { Ok(tag) }
                },
            );
            assert_eq!(visits, (stop + 1).min(total));
            assert_eq!(result, if stop < total { Err(stop) } else { Ok("div") });
        }
    }
}

#[test]
fn a_section_read_error_takes_priority_over_empty_record_hints() {
    use superadmin::privacypages::{RecordSection, record_section};
    for section in ["lead", "consent", "dataRequests"] {
        for absent in [false, true] {
            for count in [None, Some(0.0), Some(2.0)] {
                assert_eq!(
                    record_section(section, true, absent, count),
                    RecordSection::Unreadable
                );
            }
        }
    }
}

#[test]
fn empty_rights_history_is_a_list_while_other_sections_explain_missing_records() {
    use superadmin::privacypages::{RecordSection, record_section};
    assert_eq!(
        record_section("lead", false, true, None),
        RecordSection::Empty("this address is not a marketing lead")
    );
    assert_eq!(
        record_section("lead", false, false, None),
        RecordSection::Content
    );
    assert_eq!(
        record_section("consent", false, false, Some(0.0)),
        RecordSection::Empty("no consent decisions are linked to this address")
    );
    assert_eq!(
        record_section("consent", false, false, Some(1.0)),
        RecordSection::Content
    );
    assert_eq!(
        record_section("dataRequests", false, false, Some(0.0)),
        RecordSection::Content
    );
}

fn open_request(
    id: &'static str,
    days: f64,
    tone: &'static str,
) -> superadmin::privacypages::RequestRow<&'static str> {
    use superadmin::privacypages::{Deadline, RequestRow};
    RequestRow {
        id,
        subject: "link",
        kind: "Access",
        received: "Monday",
        deadline: Some(Deadline { days, tone }),
        status: "received".to_owned(),
        label: "Received",
        control: "form",
    }
}

#[test]
fn the_request_queue_preserves_column_order_row_identity_and_update_controls() {
    let mut rendered = Vec::new();
    let mut closed = open_request("second", 0.0, "later");
    closed.deadline = None;
    closed.status = "fulfilled".to_owned();
    closed.label = "Fulfilled";
    let result = superadmin::privacypages::request_table(
        "entry",
        vec![open_request("first", 1.0, "soon"), closed],
        |tag, p, key, c| {
            rendered.push((tag, p, key, c));
            Ok::<_, ()>(key.unwrap_or(tag))
        },
    );
    assert_eq!(result, Ok("div"));
    let headers: Vec<_> = rendered
        .iter()
        .filter(|v| v.0 == "th")
        .map(|v| v.1["children"].as_str().unwrap())
        .collect();
    assert_eq!(
        headers,
        [
            "Subject", "Type", "Received", "Deadline", "Status", "Action"
        ]
    );
    assert!(
        rendered[5].1["className"]
            .as_str()
            .unwrap()
            .ends_with(" text-right")
    );
    for (offset, id, label) in [(8, "first", "Received"), (18, "second", "Fulfilled")] {
        assert_eq!(rendered[offset + 1].3, [label]);
        assert_eq!(rendered[offset + 2].3, ["form"]);
        for (index, child) in ["link", "Access", "Monday", "span", "span", "div"]
            .into_iter()
            .enumerate()
        {
            let cell = &rendered[offset + 3 + index];
            assert_eq!(cell.0, "td");
            assert_eq!(cell.3, [child]);
        }
        let row = &rendered[offset + 9];
        assert_eq!(row.2, Some(id));
        assert_eq!(row.3, ["td"; 6]);
    }
    assert_eq!(rendered[18].1["children"], "Closed");
    assert!(
        rendered[19].1["className"]
            .as_str()
            .unwrap()
            .contains("--avatar-green-bg")
    );
    assert_eq!(rendered[28].3, ["first", "second"]);
    assert_eq!(rendered[29].3, ["thead", "tbody"]);
    assert_eq!(rendered[31].3, ["table", "p"]);
    assert_eq!(rendered[32].3, ["entry", "div"]);
}

#[test]
fn countdowns_keep_the_deadline_and_status_colors_independent() {
    use serde_json::json;
    for (tone, days, words, color, status, badge) in [
        (
            "overdue",
            1.0,
            json!(["Overdue by ", 1.0, " ", "day"]),
            "--danger-bg",
            "received",
            "--blue-soft",
        ),
        (
            "soon",
            0.0,
            json!(["Due in ", 0.0, " ", "days"]),
            "--warn-bg",
            "rejected",
            "--inset",
        ),
        (
            "later",
            12.0,
            json!(["Due in ", 12.0, " ", "days"]),
            "--inset",
            "in_progress",
            "--warn-bg",
        ),
        (
            "later",
            f64::NAN,
            json!(["Due in ", "NaN", " ", "days"]),
            "--inset",
            "unknown",
            "undefined",
        ),
    ] {
        let mut row = open_request("row", days, tone);
        row.status = status.to_owned();
        let mut badges = Vec::new();
        superadmin::privacypages::request_table("log", vec![row], |tag, p, _, _| {
            if tag == "span" {
                badges.push(p)
            }
            Ok::<_, ()>(tag)
        })
        .unwrap();
        assert_eq!(badges.len(), 2);
        assert_eq!(badges[0]["children"], words);
        for (item, expected) in badges.iter().zip([color, badge]) {
            assert!(item["className"].as_str().unwrap().contains(expected));
        }
    }
}

#[test]
fn an_empty_queue_keeps_the_log_form_and_every_failed_element_stops_rendering() {
    for (count, total) in [(0, 4), (1, 23)] {
        for stop in 0..=total {
            let mut visits = 0;
            let rows = (0..count)
                .map(|_| open_request("row", 2.0, "soon"))
                .collect();
            let result = superadmin::privacypages::request_table("log", rows, |tag, p, _, c| {
                if count == 0 && visits == 0 {
                    assert_eq!(p["children"], "No data-subject requests logged yet.");
                }
                if visits == total - 1 {
                    assert_eq!(c, ["log", "div"]);
                }
                visits += 1;
                if visits == stop + 1 {
                    Err(stop)
                } else {
                    Ok(tag)
                }
            });
            assert_eq!(visits, (stop + 1).min(total));
            assert_eq!(result, if stop < total { Err(stop) } else { Ok("div") });
        }
    }
}

use superadmin::privacypages::fields::{
    self, Prop,
    Prop::{Bound, Required, Text},
};

#[test]
fn the_received_date_has_a_limit_but_never_a_default() {
    let mut nodes = Vec::new();
    let roots = fields::intake(
        "a@example.test",
        "objection",
        "2027-01-03",
        &mut |tag, props, children| {
            nodes.push((tag, props.to_vec(), children));
            Ok::<_, ()>(tag)
        },
    )
    .unwrap();
    assert_eq!(roots, ["div"; 4]);
    assert_eq!(nodes[3].2, ["h2", "label", "input"]);
    assert!(nodes[1].1.contains(&Text("htmlFor", "dr-email")));
    assert!(
        nodes[2]
            .1
            .contains(&Bound("defaultValue", "a@example.test"))
    );
    assert!(nodes[2].1.contains(&Required));
    assert!(nodes[8].1.contains(&Bound("defaultValue", "objection")));
    assert_eq!(nodes[8].2, ["option"; 4]);
    assert_eq!(nodes[11].0, "input");
    let date = &nodes[11].1;
    assert!(date.contains(&Bound("max", "2027-01-03")));
    assert!(date.contains(&Required));
    assert!(!date.iter().any(|prop| matches!(
        prop,
        Bound("defaultValue" | "value", _) | Text("defaultValue" | "value", _)
    )));
    assert!(nodes[14].1.contains(&Text("name", "notes")));
    assert!(!nodes[14].1.contains(&Required));
    assert_eq!(nodes[15].1[0], Text("htmlFor", "dr-notes"));
}

#[test]
fn row_updates_bind_the_selected_request_and_the_persisted_status() {
    let mut nodes = Vec::new();
    let roots = fields::update(
        "r27",
        "fulfilled",
        "status-r27",
        ["Status for ", "subject@example.test"],
        &mut |tag, props, children| {
            nodes.push((tag, props.to_vec(), children));
            Ok::<_, ()>(tag)
        },
    )
    .unwrap();
    assert_eq!(roots, ["input", "input", "label", "select"]);
    assert_eq!(
        nodes[0].1,
        [
            Text("type", "hidden"),
            Text("name", "id"),
            Bound("value", "r27")
        ]
    );
    assert_eq!(
        nodes[1].1,
        [
            Text("type", "hidden"),
            Text("name", "expectedStatus"),
            Bound("value", "fulfilled")
        ]
    );
    assert!(nodes[2].1.contains(&Bound("htmlFor", "status-r27")));
    assert_eq!(nodes[2].2, ["Status for ", "subject@example.test"]);
    assert!(nodes[7].1.contains(&Bound("id", "status-r27")));
    assert!(nodes[7].1.contains(&Bound("defaultValue", "fulfilled")));
    assert_eq!(nodes[7].2, ["option"; 4]);
    for ((_, attrs, _), (value, label)) in nodes[3..7].iter().zip([
        ("received", "Received"),
        ("in_progress", "In progress"),
        ("fulfilled", "Fulfilled"),
        ("rejected", "Rejected"),
    ]) {
        assert_eq!(
            *attrs,
            [
                Text("key", value),
                Text("value", value),
                Text("children", label)
            ]
        );
    }
}

#[test]
fn field_errors_stop_before_any_later_control() {
    for (intake, steps) in [(true, 17), (false, 8)] {
        for stop in 0..=steps {
            let mut visits = 0;
            let mut draw = |_: &'static str, _: &[Prop<usize>], _: Vec<usize>| {
                let current = visits;
                visits += 1;
                if current == stop {
                    Err(current)
                } else {
                    Ok(current)
                }
            };
            let result = if intake {
                fields::intake(1, 2, 3, &mut draw)
            } else {
                fields::update(1, 2, 3, [4, 5], &mut draw)
            };
            assert_eq!(visits, (stop + 1).min(steps));
            assert_eq!(result.err(), (stop < steps).then_some(stop));
        }
    }
}

#[test]
fn the_register_and_history_share_the_form_choices() {
    use fields::RequestField::{Status, Type};

    assert_eq!((Type.name(), Status.name()), ("type", "status"));
    for &(key, text) in fields::TYPES {
        assert_eq!(Type.label(key), Some(text));
        assert_eq!(Status.label(key), None);
    }
    for &(key, text) in fields::STATUSES {
        assert_eq!(Status.label(key), Some(text));
        assert_eq!(Type.label(key), None);
    }
}

#[test]
fn unrecognized_history_values_are_left_for_the_original_field() {
    use fields::RequestField::{Status, Type};

    for raw in [
        "",
        "Access",
        "access ",
        "FULFILLED",
        "in-progress",
        "constructor",
        "__proto__",
        "受理",
    ] {
        assert_eq!(Type.label(raw), None);
        assert_eq!(Status.label(raw), None);
    }
}
