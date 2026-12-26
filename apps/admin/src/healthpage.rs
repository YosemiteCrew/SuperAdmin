#[derive(Debug, PartialEq)]
pub enum Node<T> {
    Text(&'static str),
    Value(T),
    Element {
        tag: &'static str,
        class: String,
        hidden: bool,
        date_time: Option<T>,
        children: Vec<Node<T>>,
    },
}

use Node::{Element, Text, Value};

fn element<T>(tag: &'static str, class: impl Into<String>, children: Vec<Node<T>>) -> Node<T> {
    Element {
        tag,
        class: class.into(),
        hidden: false,
        date_time: None,
        children,
    }
}

fn dot<T>(ok: bool, small: bool) -> Node<T> {
    let size = if small { "h-[7px] w-[7px]" } else { "h-2 w-2" };
    let color = if ok {
        "bg-[var(--success)]"
    } else {
        "bg-[var(--danger)]"
    };
    Element {
        tag: "span",
        class: format!("inline-block flex-none rounded-full {size} {color}"),
        hidden: true,
        date_time: None,
        children: vec![],
    }
}

pub fn page<T>(services_up: bool, intake_ready: bool, report: T) -> Node<T> {
    let ok = services_up && intake_ready;
    let status = if ok {
        "All systems operational"
    } else if services_up {
        "Setup incomplete"
    } else {
        "Degraded"
    };
    let colors = if ok {
        "border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]"
    } else {
        "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]"
    };
    let heading = element(
        "h1",
        "font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
        vec![Text("System health")],
    );
    let description = element(
        "p",
        "text-[13.5px] text-[color:var(--ink-muted)]",
        vec![Text("Live status of services and runtime environment")],
    );
    let title = element("div", "flex flex-col gap-1", vec![heading, description]);
    let badge = element(
        "div",
        format!(
            "inline-flex h-9 flex-none items-center gap-2 self-start rounded-full border px-[14px] text-[12.5px] font-bold {colors}"
        ),
        vec![dot(ok, true), Text(status)],
    );
    let header = element(
        "header",
        "flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between",
        vec![title, badge],
    );
    element(
        "div",
        "flex flex-col gap-[22px]",
        vec![header, Value(report)],
    )
}

fn card<T>(title: &'static str, rows: Vec<Node<T>>) -> Node<T> {
    let heading = element(
        "h2",
        "border-b border-[var(--hairline)] bg-[var(--screen-2)] px-5 py-[11px] text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
        vec![Text(title)],
    );
    let body = element("div", "flex flex-col px-5 py-1", rows);
    element(
        "section",
        "flex flex-col overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
        vec![heading, body],
    )
}

fn row<T>(label: &'static str, value: Node<T>, mono: bool) -> Node<T> {
    let font = if mono { "font-mono" } else { "" };
    let label = element(
        "span",
        "text-[13px] text-[color:var(--ink-faint)]",
        vec![Text(label)],
    );
    let value = element(
        "span",
        format!("text-right text-[13.5px] font-semibold text-[color:var(--ink)] {font}"),
        vec![value],
    );
    element(
        "div",
        "flex items-center justify-between gap-4 border-b border-[var(--hairline-soft)] py-[10px] last:border-b-0",
        vec![label, value],
    )
}

fn status<T>(ok: bool, value: Node<T>) -> Node<T> {
    element(
        "span",
        "flex items-center justify-end gap-2",
        vec![dot(ok, false), value],
    )
}

fn key<T>(configured: bool) -> Node<T> {
    let label = if configured {
        "Configured"
    } else {
        "Not configured"
    };
    row("Shared key", status(configured, Text(label)), false)
}

pub enum Submission<T> {
    Unavailable,
    Empty,
    Received { iso: T, utc: T, age: T },
}

fn newest<T>(value: Submission<T>) -> Node<T> {
    match value {
        Submission::Unavailable => element(
            "span",
            "text-[color:var(--danger-text)]",
            vec![Text("Unavailable")],
        ),
        Submission::Empty => Text("None received"),
        Submission::Received { iso, utc, age } => {
            let time = Element {
                tag: "time",
                class: String::new(),
                hidden: false,
                date_time: Some(iso),
                children: vec![Value(utc)],
            };
            let age = element(
                "span",
                "text-[11.5px] font-medium text-[color:var(--ink-faint)]",
                vec![Value(age)],
            );
            element(
                "span",
                "flex flex-col items-end gap-0.5 tabular-nums",
                vec![time, age],
            )
        }
    }
}

pub struct Report<T> {
    pub ok: bool,
    pub service: T,
    pub users: T,
    pub admins: T,
    pub env: T,
    pub node: T,
    pub build: T,
    pub uptime: T,
    pub rss: T,
    pub heap: T,
    pub contact: bool,
    pub submission: Submission<T>,
    pub consent: bool,
}

pub fn report<T>(h: Report<T>) -> Node<T> {
    let services = card(
        "Services",
        vec![
            row("SuperTokens core", status(h.ok, Value(h.service)), false),
            row("Total users", Value(h.users), false),
            row("Super admins", Value(h.admins), false),
        ],
    );
    let runtime = card(
        "Runtime",
        vec![
            row("Environment", Value(h.env), false),
            row("Node.js", Value(h.node), true),
            row("Build", Value(h.build), true),
            row("Process uptime", Value(h.uptime), false),
        ],
    );
    let memory = card(
        "Memory",
        vec![
            row("RSS", Value(h.rss), false),
            row("Heap used", Value(h.heap), false),
        ],
    );
    let contact = card(
        "Contact intake",
        vec![
            key(h.contact),
            row("Newest submission", newest(h.submission), false),
        ],
    );
    let consent = card("Consent intake", vec![key(h.consent)]);
    element(
        "div",
        "grid grid-cols-1 gap-4 lg:grid-cols-2",
        vec![services, runtime, memory, contact, consent],
    )
}

pub fn age<E>(
    now: f64,
    timestamp: f64,
    number: impl FnOnce(f64) -> Result<String, E>,
) -> Result<String, E> {
    let minutes = ((now - timestamp) / 60_000.0).floor();
    if minutes < 1.0 {
        return Ok("just now".into());
    }
    if minutes < 60.0 {
        return Ok(format!("{} min ago", number(minutes)?));
    }
    let hours = (minutes / 60.0).floor();
    if hours < 24.0 {
        return Ok(format!("{} hr ago", number(hours)?));
    }
    let days = (hours / 24.0).floor();
    let suffix = if days == 1.0 { "" } else { "s" };
    Ok(format!("{} day{suffix} ago", number(days)?))
}
