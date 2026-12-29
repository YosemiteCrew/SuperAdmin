use superadmin::approvals::{Card, Node, card, page, query};

type View = Node<&'static str>;

fn children(node: &View) -> &[View] {
    match node {
        Node::Element { children, .. } | Node::List(children) => children,
        _ => panic!("expected children"),
    }
}

fn prop<'a>(node: &'a View, key: &str) -> &'a View {
    let Node::Element { props, .. } = node else {
        panic!("expected element")
    };
    &props.iter().find(|(k, _)| *k == key).unwrap().1
}

fn text(value: &str) -> View {
    Node::Text(value.into())
}

#[test]
fn scalar_query_and_tab_links() {
    let keys = ["production".into(), "development".into()];
    for (demo, env, expected, prod, dev) in [
        (None, None, "production", "", "?env=development"),
        (
            Some("01"),
            Some("Development"),
            "production",
            "",
            "?env=development",
        ),
        (
            Some("1"),
            Some("production"),
            "production",
            "?demo=1",
            "?demo=1&env=development",
        ),
        (
            Some("1"),
            Some("development"),
            "development",
            "?demo=1",
            "?demo=1&env=development",
        ),
        (
            None,
            Some("development"),
            "development",
            "",
            "?env=development",
        ),
    ] {
        let q = query(demo, env, &keys, "production");
        assert_eq!(q.demo, demo == Some("1"));
        assert_eq!(q.environment, expected);
        assert_eq!(q.suffix, if expected == "production" { prod } else { dev });
        assert_eq!(q.tabs["production"], format!("/approvals{prod}"));
        assert_eq!(q.tabs["development"], format!("/approvals{dev}"));
    }
}

fn screen(rows: Vec<(&'static str, &'static str)>, error: Option<&'static str>) -> View {
    page(
        rows,
        "development",
        "?demo=1&env=development",
        "now",
        "tabs",
        error,
    )
}

fn count(root: &View) -> &View {
    &children(&children(&children(root)[0])[0])[1]
}

#[test]
fn queue_spacing_belongs_to_the_page_and_not_the_tabs() {
    let root = screen(vec![], None);
    assert_eq!(prop(&root, "className"), &text("flex flex-col gap-[22px]"));
    let Node::Element { tag, props, .. } = &children(&root)[1] else {
        panic!("expected environment tabs")
    };
    assert_eq!(*tag, "EnvironmentTabs");
    assert!(!props.iter().any(|(key, _)| *key == "className"));
}

#[test]
fn clear_queue_keeps_zero_and_accessible_icon() {
    let root = screen(vec![], None);
    let content = children(&root);
    assert_eq!(children(count(&root)), [Node::Number(0), text(" waiting")]);
    assert_eq!(content[2], Node::Null);
    let clear = children(&content[3]);
    assert_eq!(
        children(&clear[1]),
        [text("No businesses waiting for approval.")]
    );
    let icon = &children(&clear[0])[0];
    assert_eq!(prop(icon, "aria-hidden"), &Node::True);
    assert_eq!(prop(icon, "size"), &Node::Number(23));
    assert_eq!(content[4], Node::Null);
}

#[test]
fn failures_hide_count_and_clear_message_but_keep_returned_cards() {
    for rows in [vec![], vec![("id", "org")]] {
        let root = screen(rows.clone(), Some("<&>"));
        let content = children(&root);
        assert_eq!(count(&root), &Node::Null);
        assert_eq!(children(&children(&content[2])[1]), [Node::Value("<&>")]);
        assert_eq!(content[3], Node::Null);
        assert_eq!(content[4] == Node::Null, rows.is_empty());
    }
}

#[test]
fn queue_preserves_order_duplicates_navigation_and_context() {
    let root = screen(vec![("b", "first"), ("a", "second"), ("b", "third")], None);
    let content = children(&root);
    assert_eq!(children(count(&root))[0], Node::Number(3));
    assert_eq!(prop(&content[1], "active"), &Node::Value("development"));
    assert_eq!(prop(&content[1], "hrefFor"), &Node::Value("tabs"));
    let cards = children(&children(&content[4])[0]);
    assert_eq!(cards.len(), 3);
    for (card, (key, org)) in cards
        .iter()
        .zip([("b", "first"), ("a", "second"), ("b", "third")])
    {
        assert_eq!(prop(card, "key"), &Node::Value(key));
        assert_eq!(prop(card, "org"), &Node::Value(org));
        assert_eq!(prop(card, "now"), &Node::Value("now"));
        assert_eq!(prop(card, "suffix"), &text("?demo=1&env=development"));
    }
    assert_eq!(
        prop(&children(&content[5])[2], "href"),
        &text("/organizations?demo=1&env=development")
    );
}

#[test]
fn card_dates_facts_and_actions() {
    for (registered, created, date, wait) in [
        (None, f64::NAN, text("an unknown date"), "Waiting"),
        (
            Some("Jan 1, 1970"),
            0.0,
            Node::Value("Jan 1, 1970"),
            "Waiting 1 day",
        ),
    ] {
        let item = card(Card {
            kind: "TYPE",
            href: "/organizations/<&>",
            name: "A & B",
            lower_kind: "type",
            registered,
            created,
            now: 86_400_000.0,
            id: "id",
            action_name: "A & B",
            environment: "development",
            members: Some("0"),
            website: None,
            phone: Some(" "),
            tax: None,
        });
        let top = children(&children(&item)[0]);
        let detail = children(&children(&top[0])[1]);
        assert_eq!(prop(&detail[0], "href"), &Node::Value("/organizations/<&>"));
        assert_eq!(children(&detail[0]), [Node::Value("A & B")]);
        let info = children(&detail[1]);
        assert_eq!(prop(&info[1], "aria-hidden"), &Node::True);
        assert_eq!(children(&info[2]), [text("Registered "), date]);
        assert_eq!(children(&info[3]), [text(wait)]);
        assert_eq!(prop(&top[1], "state"), &text("pending"));
        assert_eq!(prop(&top[1], "organizationId"), &Node::Value("id"));
        assert_eq!(prop(&top[1], "environment"), &Node::Value("development"));
        let facts = children(&children(&item)[1]);
        assert_eq!(facts.len(), 4);
        for (fact, (label, value)) in facts.iter().zip([
            ("Members", Node::Value("0")),
            ("Website", text("Not provided")),
            ("Phone", Node::Value(" ")),
            ("Tax ID", text("Not provided")),
        ]) {
            assert_eq!(children(&children(fact)[0]), [text(label)]);
            assert_eq!(children(&children(fact)[1]), [value]);
        }
    }
}
