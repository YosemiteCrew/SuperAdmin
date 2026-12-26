use superadmin::healthpage::{Node, Report, Submission, age, page, report};

#[test]
fn age_uses_whole_units_and_preserves_number_formatting() {
    for (ms, expected) in [
        (-1.0, "just now"),
        (59999.9, "just now"),
        (60000.0, "1 min ago"),
        (3599999.0, "59 min ago"),
        (3600000.0, "1 hr ago"),
        (86399999.0, "23 hr ago"),
        (86400000.0, "1 day ago"),
        (172799999.0, "1 day ago"),
        (172800000.0, "2 days ago"),
        (f64::NAN, "NaN days ago"),
    ] {
        assert_eq!(
            age(ms + 100.0, 100.0, |n| Ok::<_, ()>(n.to_string())).unwrap(),
            expected
        );
    }
    assert_eq!(age(0.0, 0.0, |_| Err("unexpected")), Ok("just now".into()));
    assert_eq!(age(60000.0, 0.0, |_| Err("number")), Err("number"));
}

type Tree = Node<&'static str>;

fn children(node: &Tree) -> &[Tree] {
    match node {
        Node::Element { children, .. } => children,
        _ => panic!("expected element"),
    }
}

fn class(node: &Tree) -> &str {
    match node {
        Node::Element { class, .. } => class,
        _ => panic!("expected element"),
    }
}

#[test]
fn outage_precedes_setup_and_only_ready_services_are_green() {
    for (up, ready, label) in [
        (false, false, "Degraded"),
        (false, true, "Degraded"),
        (true, false, "Setup incomplete"),
        (true, true, "All systems operational"),
    ] {
        let tree = page(up, ready, "report");
        assert_eq!(children(&tree)[1], Node::Value("report"));
        let header = children(&children(&tree)[0]);
        let badge = &header[1];
        assert_eq!(children(badge)[1], Node::Text(label));
        let dot = &children(badge)[0];
        assert!(matches!(
            dot,
            Node::Element {
                tag: "span",
                hidden: true,
                ..
            }
        ));
        assert!(class(dot).contains("h-[7px] w-[7px]"));
        let ok = up && ready;
        assert!(class(dot).contains(if ok { "--success" } else { "--danger" }));
        assert!(class(badge).contains(if ok {
            "--avatar-green-bg"
        } else {
            "--danger-bg"
        }));
    }
}

fn dashboard(submission: Submission<&'static str>) -> Tree {
    report(Report {
        ok: false,
        service: "failed",
        users: "123",
        admins: "1",
        env: "test",
        node: "v22",
        build: "abcdefg",
        uptime: "5m",
        rss: "10 MB",
        heap: "3 / 6 MB",
        contact: false,
        submission,
        consent: true,
    })
}

fn value(card: &Tree, index: usize) -> &Tree {
    let rows = children(&children(card)[1]);
    &children(&children(&rows[index])[1])[0]
}

#[test]
fn report_keeps_cards_and_rows_in_order_with_independent_indicators() {
    let tree = dashboard(Submission::Empty);
    let cards = children(&tree);
    let expected = [
        (
            "Services",
            &["SuperTokens core", "Total users", "Super admins"][..],
        ),
        (
            "Runtime",
            &["Environment", "Node.js", "Build", "Process uptime"],
        ),
        ("Memory", &["RSS", "Heap used"]),
        ("Contact intake", &["Shared key", "Newest submission"]),
        ("Consent intake", &["Shared key"]),
    ];
    assert_eq!(cards.len(), expected.len());
    for (card, (title, labels)) in cards.iter().zip(expected) {
        assert!(matches!(card, Node::Element { tag: "section", .. }));
        assert_eq!(children(&children(card)[0]), [Node::Text(title)]);
        let rows = children(&children(card)[1]);
        assert_eq!(rows.len(), labels.len());
        for (row, label) in rows.iter().zip(labels) {
            assert_eq!(children(&children(row)[0]), [Node::Text(label)]);
            assert_eq!(
                class(&children(row)[1]).ends_with("font-mono"),
                matches!(*label, "Node.js" | "Build")
            );
        }
    }
    assert_eq!(value(&cards[0], 1), &Node::Value("123"));
    assert_eq!(value(&cards[2], 1), &Node::Value("3 / 6 MB"));
    for (index, label, color) in [
        (0, Node::Value("failed"), "--danger"),
        (3, Node::Text("Not configured"), "--danger"),
        (4, Node::Text("Configured"), "--success"),
    ] {
        let signal = children(value(&cards[index], 0));
        assert_eq!(signal[1], label);
        assert!(class(&signal[0]).contains(color));
        assert!(class(&signal[0]).contains("h-2 w-2"));
    }
}

#[test]
fn newest_submission_distinguishes_absence_failure_and_timestamp() {
    let empty = dashboard(Submission::Empty);
    assert_eq!(value(&children(&empty)[3], 1), &Node::Text("None received"));
    let unavailable = dashboard(Submission::Unavailable);
    let warning = value(&children(&unavailable)[3], 1);
    assert!(class(warning).contains("--danger-text"));
    assert_eq!(children(warning), [Node::Text("Unavailable")]);
    let received = dashboard(Submission::Received {
        iso: "iso",
        utc: "utc",
        age: "age",
    });
    let parts = children(value(&children(&received)[3], 1));
    assert!(matches!(
        parts[0],
        Node::Element {
            tag: "time",
            date_time: Some("iso"),
            ..
        }
    ));
    assert_eq!(children(&parts[0]), [Node::Value("utc")]);
    assert_eq!(children(&parts[1]), [Node::Value("age")]);
}
