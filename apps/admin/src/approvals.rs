use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Debug)]
pub struct Query {
    pub demo: bool,
    pub environment: String,
    pub suffix: String,
    pub tabs: BTreeMap<String, String>,
}

pub fn query(
    demo: Option<&str>,
    env: Option<&str>,
    environments: &[String],
    fallback: &str,
) -> Query {
    let demo = demo == Some("1");
    let environment = environments
        .iter()
        .find(|key| Some(key.as_str()) == env)
        .map_or(fallback, String::as_str);
    let suffix = |key: &str| match (demo, key == fallback) {
        (false, true) => String::new(),
        (true, true) => "?demo=1".into(),
        (false, false) => format!("?env={key}"),
        (true, false) => format!("?demo=1&env={key}"),
    };
    Query {
        demo,
        environment: environment.into(),
        suffix: suffix(environment),
        tabs: environments
            .iter()
            .map(|key| (key.clone(), format!("/approvals{}", suffix(key))))
            .collect(),
    }
}

#[derive(Debug, PartialEq)]
pub enum Node<T> {
    Text(String),
    Value(T),
    List(Vec<Self>),
    Number(u32),
    True,
    Null,
    Element {
        tag: &'static str,
        props: Vec<(&'static str, Self)>,
        children: Vec<Self>,
    },
}

use Node::{Null, Number, True, Value};

fn text<T>(s: impl Into<String>) -> Node<T> {
    Node::Text(s.into())
}

fn el<T>(
    tag: &'static str,
    class: &'static str,
    mut props: Vec<(&'static str, Node<T>)>,
    children: Vec<Node<T>>,
) -> Node<T> {
    if !class.is_empty() {
        props.push(("className", text(class)));
    }
    Node::Element {
        tag,
        props,
        children,
    }
}

fn fact<T>(label: &str, value: Option<T>) -> Node<T> {
    let title = el(
        "dt",
        "text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
        vec![],
        vec![text(label)],
    );
    let detail = match value {
        Some(value) => el(
            "dd",
            "break-words text-[13px] text-[color:var(--ink)]",
            vec![],
            vec![Value(value)],
        ),
        None => el(
            "dd",
            "text-[13px] italic text-[color:var(--ink-muted)]",
            vec![],
            vec![text("Not provided")],
        ),
    };
    el(
        "div",
        "flex min-w-0 flex-col gap-0.5",
        vec![],
        vec![title, detail],
    )
}

pub struct Card<T> {
    pub kind: T,
    pub href: T,
    pub name: T,
    pub lower_kind: T,
    pub registered: Option<T>,
    pub created: f64,
    pub now: f64,
    pub id: T,
    pub action_name: T,
    pub environment: T,
    pub members: Option<T>,
    pub website: Option<T>,
    pub phone: Option<T>,
    pub tax: Option<T>,
}

pub fn card<T>(row: Card<T>) -> Node<T> {
    let avatar = el(
        "OrganizationAvatar",
        "",
        vec![("type", Value(row.kind))],
        vec![],
    );
    let link = el(
        "Link",
        "truncate text-[15px] font-bold text-[color:var(--ink)] hover:underline",
        vec![("href", Value(row.href))],
        vec![Value(row.name)],
    );
    let kind = el("span", "capitalize", vec![], vec![Value(row.lower_kind)]);
    let dot = el("span", "", vec![("aria-hidden", True)], vec![text("·")]);
    let date = row
        .registered
        .map_or_else(|| text("an unknown date"), Value);
    let registered = el("span", "", vec![], vec![text("Registered "), date]);
    let wait = crate::organizations::waiting_label(row.created, row.now);
    let badge = el(
        "span",
        "rounded-full border border-[var(--warn-border)] bg-[var(--warn-bg)] px-2.5 py-0.5 text-[11px] font-semibold text-[color:var(--warn-text)]",
        vec![],
        vec![text(wait)],
    );
    let info = el(
        "p",
        "flex flex-wrap items-center gap-x-2 gap-y-1 text-[12.5px] text-[color:var(--ink-muted)]",
        vec![],
        vec![kind, dot, registered, badge],
    );
    let details = el(
        "div",
        "flex min-w-0 flex-col gap-1.5",
        vec![],
        vec![link, info],
    );
    let business = el(
        "div",
        "flex min-w-0 items-start gap-3",
        vec![],
        vec![avatar, details],
    );
    let actions = el(
        "OrganizationRowActions",
        "",
        vec![
            ("organizationId", Value(row.id)),
            ("name", Value(row.action_name)),
            ("state", text("pending")),
            ("environment", Value(row.environment)),
        ],
        vec![],
    );
    let top = el(
        "div",
        "flex flex-col gap-4 p-5 sm:flex-row sm:items-start sm:justify-between",
        vec![],
        vec![business, actions],
    );
    let facts = el(
        "dl",
        "grid grid-cols-2 gap-x-6 gap-y-3 border-t border-[var(--hairline)] px-5 py-4 sm:grid-cols-4",
        vec![],
        vec![
            fact("Members", row.members),
            fact("Website", row.website),
            fact("Phone", row.phone),
            fact("Tax ID", row.tax),
        ],
    );
    el(
        "li",
        "rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
        vec![],
        vec![top, facts],
    )
}

fn empty<T>(message: Node<T>, display: bool) -> Node<T> {
    let icon = el(
        "IoCheckmarkDoneOutline",
        "",
        vec![("size", Number(23)), ("aria-hidden", True)],
        vec![],
    );
    let mark = el(
        "span",
        "flex h-[52px] w-[52px] items-center justify-center rounded-2xl bg-[var(--nav-active-bg)] text-[color:var(--nav-active)]",
        vec![],
        vec![icon],
    );
    let class = if display {
        "font-[family-name:var(--font-serif-display)] text-[18px] font-normal tracking-[-0.01em] text-[color:var(--ink)]"
    } else {
        "max-w-[520px] text-[13px] leading-[1.6] text-balance text-[color:var(--ink-muted)]"
    };
    let label = el("span", class, vec![], vec![message]);
    el(
        "div",
        "flex flex-col items-center gap-[10px] rounded-[18px] border border-dashed border-[var(--divider)] bg-[var(--screen)] px-10 py-[38px] text-center",
        vec![],
        vec![mark, label],
    )
}

const LINK: &str = "font-semibold text-[color:var(--ink)] hover:underline";

pub fn page<T: Copy>(
    queue: Vec<(T, T)>,
    environment: T,
    suffix: &str,
    now: T,
    href_for: T,
    error: Option<T>,
) -> Node<T> {
    let count = if error.is_some() {
        Null
    } else {
        el(
            "span",
            "text-[16px] italic text-[color:var(--ink-faint)]",
            vec![],
            vec![Number(queue.len() as u32), text(" waiting")],
        )
    };
    let title = el(
        "h1",
        "flex items-baseline gap-3 font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
        vec![],
        vec![text("Approvals"), count],
    );
    let users = el(
        "Link",
        LINK,
        vec![("href", text("/users"))],
        vec![text("Users")],
    );
    let intro = el(
        "p",
        "max-w-[720px] text-[13.5px] text-[color:var(--ink-muted)]",
        vec![],
        vec![
            text(
                "Businesses waiting for verification, longest wait first. Verify a business to make it visible to pet parents in the mobile app, or suspend it to keep it hidden. Open a business to see its full record and checks before you decide. People sign in without approval; manage individual accounts on",
            ),
            text(" "),
            users,
            text("."),
        ],
    );
    let header = el("header", "flex flex-col gap-1", vec![], vec![title, intro]);
    let tabs = el(
        "EnvironmentTabs",
        "",
        vec![("active", Value(environment)), ("hrefFor", Value(href_for))],
        vec![],
    );
    let failure = error.map_or(Null, |message| empty(Value(message), false));
    let clear = if error.is_none() && queue.is_empty() {
        empty(text("No businesses waiting for approval."), true)
    } else {
        Null
    };
    let list = if queue.is_empty() {
        Null
    } else {
        let cards = queue
            .into_iter()
            .map(|(key, org)| {
                el(
                    "ApprovalCard",
                    "",
                    vec![
                        ("key", Value(key)),
                        ("org", Value(org)),
                        ("now", Value(now)),
                        ("suffix", text(suffix)),
                        ("environment", Value(environment)),
                    ],
                    vec![],
                )
            })
            .collect();
        el("ul", "flex flex-col gap-4", vec![], vec![Node::List(cards)])
    };
    let directory = el(
        "Link",
        LINK,
        vec![("href", text(format!("/organizations{suffix}")))],
        vec![text("Organizations")],
    );
    let footer = el(
        "p",
        "text-[12.5px] text-[color:var(--ink-muted)]",
        vec![],
        vec![
            text("Verified and suspended businesses are on"),
            text(" "),
            directory,
            text("."),
        ],
    );
    el(
        "div",
        "flex flex-col gap-[22px]",
        vec![],
        vec![header, tabs, failure, clear, list, footer],
    )
}
