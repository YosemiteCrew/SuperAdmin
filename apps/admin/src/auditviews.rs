use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Unavailable,
    Invalid,
    Broken,
    Partial,
    Verified,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Banner {
    pub state: State,
    pub title: &'static str,
    pub tone: &'static str,
    pub role: &'static str,
    pub located: bool,
}

pub fn banner<E>(mut read: impl FnMut(&str) -> Result<bool, E>) -> Result<Option<Banner>, E> {
    use State::*;
    let state = if read("read-failed")? {
        Unavailable
    } else if read("empty")? {
        return Ok(None);
    } else if read("invalid-record")? {
        Invalid
    } else if !read("ok")? {
        Broken
    } else if read("partial")? {
        Partial
    } else {
        Verified
    };
    let (tone, title) = match state {
        Unavailable => ("partial", "Integrity check unavailable"),
        Invalid | Broken => ("broken", "Audit log integrity check failed"),
        Partial => ("partial", "Audit log integrity verified"),
        Verified => ("ok", "Audit log integrity verified"),
    };
    let alert = matches!(state, Invalid | Broken);
    Ok(Some(Banner {
        state,
        title,
        tone,
        role: if alert { "alert" } else { "status" },
        located: alert && read("located")?,
    }))
}

pub const REASONS: [(&str, &str); 2] = [
    (
        "content-altered",
        "an entry was modified after it was recorded",
    ),
    (
        "head-unchained",
        "the newest entry carries no chain link while older entries do",
    ),
];
pub const MISSING: &str = "an entry is missing or out of order";

pub fn wording(partial: bool, singular: bool) -> &'static str {
    match (partial, singular) {
        (true, true) => "entry predates",
        (true, false) => "entries predate",
        (false, true) => "entry forms",
        (false, false) => "entries form",
    }
}

const NO_MATCHES: &str = "No activity matches these filters.";

pub fn empty(timeline: bool, size: f64) -> Option<&'static str> {
    (size == 0.0).then_some(if timeline {
        "No recorded activity yet."
    } else {
        NO_MATCHES
    })
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub severity: Option<&'static str>,
    pub badge: bool,
    pub describe: bool,
}

pub fn row(level: Option<&str>, timeline: bool, show_target: bool) -> Row {
    let (severity, badge) = match level {
        None | Some("info") => (Some("info"), false),
        Some("warning") => (Some("warning"), true),
        Some("danger") => (Some("danger"), true),
        Some(_) => (None, false),
    };
    Row {
        severity,
        badge,
        describe: timeline && show_target,
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub page: f64,
    pub total_pages: f64,
    pub total: f64,
    pub requested: f64,
    pub has_events: bool,
    pub unavailable: bool,
    pub severities: [String; 3],
}

#[derive(Debug, PartialEq)]
pub enum Attribute<'a> {
    Text(&'a str),
    Flag(bool),
    Field(&'static str),
    Destination(f64),
    Parts(serde_json::Value),
}

use Attribute::{Destination, Field, Flag, Parts, Text};

pub type Attributes<'a> = &'a [(&'static str, Attribute<'a>)];

const PAGE_LINK: &str = "inline-flex h-8 items-center gap-1.5 rounded-full border border-[color:var(--divider)] px-3.5 text-[12.5px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--pill-raised)]";
const INPUT: &str = "h-10 rounded-xl border border-[color:var(--hairline)] bg-[var(--field-bg)] px-4 text-[13px] text-[color:var(--ink)] outline-none transition-colors focus:border-[color:var(--blue)]";

fn history_heading<T, E>(
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let subtitle = draw(
        "span",
        &[
            (
                "className",
                Text("text-[16px] italic text-[color:var(--ink-faint)]"),
            ),
            ("children", Text("Every privileged action, newest first")),
        ],
        vec![],
    )?;
    let title = draw("Text", &[("children", Text("Audit log"))], vec![])?;
    let space = draw("Text", &[("children", Text(" "))], vec![])?;
    let title = draw(
        "h1",
        &[(
            "className",
            Text(
                "m-0 flex items-baseline gap-3 font-[family-name:var(--font-serif-display)] text-[28px] font-normal tracking-[-0.015em] text-[color:var(--ink)]",
            ),
        )],
        vec![title, space, subtitle],
    )?;
    let description = draw(
        "p",
        &[
            (
                "className",
                Text("text-[13.5px] text-[color:var(--ink-muted)]"),
            ),
            (
                "children",
                Text(
                    "Every privileged action taken in this panel — who did what, to whom, and when.",
                ),
            ),
        ],
        vec![],
    )?;
    draw(
        "header",
        &[("className", Text("flex flex-col gap-1"))],
        vec![title, description],
    )
}

fn action_menu<T, E>(
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut options = vec![draw(
        "option",
        &[("value", Text("all")), ("children", Text("All actions"))],
        vec![],
    )?];
    for &(key, label, _) in crate::audit::labels::ACTIONS {
        options.push(draw(
            "option",
            &[
                ("key", Text(key)),
                ("value", Text(key)),
                ("children", Text(label)),
            ],
            vec![],
        )?);
    }
    draw(
        "select",
        &[
            ("name", Text("action")),
            ("defaultValue", Field("action")),
            ("aria-label", Text("Filter by action")),
            ("className", Text(&format!("{INPUT} sm:w-52"))),
        ],
        options,
    )
}

fn filter_field<T, E>(
    name: &'static str,
    label: &'static str,
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let search = name == "q";
    let icon = draw(
        if search { "Search" } else { "Calendar" },
        &[
            ("aria-hidden", Flag(true)),
            (
                "className",
                Text(
                    "pointer-events-none absolute left-4 top-1/2 -translate-y-1/2 text-[14px] text-[color:var(--ink-faint)]",
                ),
            ),
        ],
        vec![],
    )?;
    let mut props = vec![
        ("type", Text(if search { "search" } else { "date" })),
        ("name", Text(name)),
        ("defaultValue", Field(if search { "search" } else { name })),
    ];
    if search {
        props.push(("placeholder", Text("Search actor or target")));
    }
    let width = if search { " sm:w-56" } else { "" };
    let class = format!("{INPUT} pl-10{width}");
    props.extend([("aria-label", Text(label)), ("className", Text(&class))]);
    let input = draw("input", &props, vec![])?;
    draw("div", &[("className", Text("relative"))], vec![icon, input])
}

fn history_filters<T, E>(
    disabled: bool,
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let actions = action_menu(draw)?;
    let search = filter_field("q", "Search by actor or target", draw)?;
    let from = filter_field("from", "From date", draw)?;
    let arrow = draw(
        "span",
        &[
            ("aria-hidden", Flag(true)),
            (
                "className",
                Text("pb-2.5 text-[12px] text-[color:var(--ink-faint)]"),
            ),
            ("children", Text("→")),
        ],
        vec![],
    )?;
    let to = filter_field("to", "To date", draw)?;
    let label = draw("span", &[("children", Text("Filter"))], vec![])?;
    let submit = draw(
        "button",
        &[
            ("type", Text("submit")),
            (
                "className",
                Text(
                    "yc-primary-button inline-flex h-10 items-center justify-center rounded-full bg-[var(--btn)] px-5 text-[13px] font-semibold text-[color:var(--btn-ink)]",
                ),
            ),
        ],
        vec![label],
    )?;
    let form = draw(
        "form",
        &[
            ("action", Text("/audit")),
            ("method", Text("get")),
            ("className", Text("flex flex-wrap items-end gap-2.5")),
        ],
        vec![actions, search, from, arrow, to, submit],
    )?;
    let export = draw(
        "Export",
        &[("filters", Field("filters")), ("disabled", Flag(disabled))],
        vec![],
    )?;
    draw(
        "div",
        &[(
            "className",
            Text("flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between"),
        )],
        vec![form, export],
    )
}

fn history_result<T, E>(
    data: &History,
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    if !data.unavailable {
        let message = if data.has_events {
            NO_MATCHES
        } else {
            "No super-admin actions have been recorded yet."
        };
        return draw(
            "Table",
            &[("events", Field("events")), ("emptyMessage", Text(message))],
            vec![],
        );
    }
    let missing = draw(
        "span",
        &[("children", Text("Audit history couldn't be loaded"))],
        vec![],
    )?;
    let retry = draw(
        "a",
        &[
            ("className", Text(PAGE_LINK)),
            ("href", Destination(data.requested)),
            ("children", Text("Retry")),
        ],
        vec![],
    )?;
    draw(
        "div",
        &[
            ("role", Text("alert")),
            (
                "className",
                Text("flex flex-wrap items-center gap-3 text-[color:var(--ink)]"),
            ),
        ],
        vec![missing, retry],
    )
}

fn pagination<T, E>(
    data: &History,
    draw: &mut impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let caption = draw(
        "span",
        &[(
            "children",
            Parts(serde_json::json!([
                "Page ",
                data.page,
                " of ",
                data.total_pages,
                " · ",
                data.total,
                " events"
            ])),
        )],
        vec![],
    )?;
    let mut links = vec![];
    if data.page > 1.0 {
        links.push(draw(
            "Link",
            &[
                ("href", Destination(data.page - 1.0)),
                ("className", Text(PAGE_LINK)),
                ("children", Text("← Previous")),
            ],
            vec![],
        )?);
    }
    if data.page < data.total_pages {
        links.push(draw(
            "Link",
            &[
                ("href", Destination(data.page + 1.0)),
                ("className", Text(PAGE_LINK)),
                ("children", Text("Next →")),
            ],
            vec![],
        )?);
    }
    let buttons = draw(
        "div",
        &[("className", Text("flex items-center gap-2"))],
        links,
    )?;
    draw(
        "nav",
        &[
            (
                "className",
                Text(
                    "flex items-center justify-between rounded-2xl border border-[color:var(--hairline)] bg-[var(--screen)] px-5 py-3 text-[12.5px] text-[color:var(--ink-muted)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
                ),
            ),
            ("aria-label", Text("Pagination")),
        ],
        vec![caption, buttons],
    )
}

pub fn history<T, E>(
    data: History,
    mut draw: impl FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let [info, warning, danger] = &data.severities;
    let legend = serde_json::json!([
        "Severity: ",
        info,
        " · ",
        warning,
        " ·",
        " ",
        danger,
        ". Warning and high-risk events are labelled in the Action column."
    ]);
    let mut children = vec![
        history_heading(&mut draw)?,
        draw("Integrity", &[("status", Field("integrity"))], vec![])?,
        history_filters(data.total == 0.0, &mut draw)?,
        draw(
            "p",
            &[
                (
                    "className",
                    Text("m-0 text-[12px] text-[color:var(--ink-faint)]"),
                ),
                ("children", Parts(legend)),
            ],
            vec![],
        )?,
        history_result(&data, &mut draw)?,
    ];
    if data.total_pages > 1.0 {
        children.push(pagination(&data, &mut draw)?);
    }
    draw(
        "div",
        &[("className", Text("flex flex-col gap-[22px]"))],
        children,
    )
}

type Paint<'a, T, E> = dyn FnMut(&'static str, Attributes<'_>, Vec<T>) -> Result<T, E> + 'a;

const CELL: &str = "px-5 py-3";

pub fn entries<T, E>(
    timeline: bool,
    size: f64,
    custom: bool,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    if let Some(fallback) = empty(timeline, size) {
        let class = if timeline {
            "p-5 text-[13.5px] text-[color:var(--ink-faint)]"
        } else {
            "rounded-[18px] border border-dashed border-[color:var(--divider)] bg-[var(--screen)] p-10 text-center text-[13px] text-[color:var(--ink-muted)]"
        };
        let message = if custom {
            Field("message")
        } else {
            Text(fallback)
        };
        return draw(
            "div",
            &[("className", Text(class)), ("children", message)],
            vec![],
        );
    }
    if timeline {
        return draw(
            "ul",
            &[
                ("className", Text("flex flex-col")),
                ("children", Field("rows")),
            ],
            vec![],
        );
    }
    let mut headings = Vec::new();
    for label in ["When", "Actor", "Action", "Target"] {
        headings.push(draw(
            "th",
            &[("className", Text(CELL)), ("children", Text(label))],
            vec![],
        )?);
    }
    let row = draw(
        "tr",
        &[(
            "className",
            Text(
                "border-b border-[color:var(--hairline)] bg-[var(--screen-2)] text-left text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
            ),
        )],
        headings,
    )?;
    let head = draw("thead", &[], vec![row])?;
    let body = draw("tbody", &[("children", Field("rows"))], vec![])?;
    let table = draw(
        "table",
        &[(
            "className",
            Text("min-w-[680px] border-collapse text-[13px]"),
        )],
        vec![head, body],
    )?;
    draw(
        "section",
        &[(
            "className",
            Text(
                "overflow-x-auto rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
            ),
        )],
        vec![table],
    )
}

fn log_time<T, E>(draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    draw(
        "time",
        &[("dateTime", Field("iso")), ("children", Field("when"))],
        vec![],
    )
}

fn indicator<T, E>(draw: &mut Paint<'_, T, E>, timeline: bool, plan: &Row) -> Result<T, E> {
    let color = match plan.severity {
        Some("danger") => "bg-[var(--danger)]",
        Some("warning") => "bg-[var(--warn)]",
        Some("info") if timeline => "bg-[var(--ink-faint)]",
        Some("info") => "bg-[var(--ink-faint2)]",
        _ => "undefined",
    };
    let dot_class = format!(
        "{}inline-block h-2 w-2 flex-none rounded-full {color}",
        if timeline { "mt-1.5 " } else { "" }
    );
    draw(
        "span",
        &[("aria-hidden", Flag(true)), ("className", Text(&dot_class))],
        vec![],
    )
}

fn badge<T, E>(draw: &mut Paint<'_, T, E>, timeline: bool, danger: bool) -> Result<T, E> {
    let style = if timeline {
        "ml-2 inline-flex items-center rounded-full border px-[7px] py-[1.5px] text-[9.5px] font-bold uppercase tracking-[0.06em]"
    } else {
        "inline-flex flex-none items-center rounded-full border px-[9px] py-[2.5px] text-[10px] font-bold uppercase tracking-[0.06em]"
    };
    let tone = if danger {
        "border-[color:var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]"
    } else {
        "border-[color:var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]"
    };
    let badge = format!("{style} {tone}");
    draw(
        "span",
        &[
            ("aria-hidden", Flag(true)),
            ("className", Text(&badge)),
            ("children", Field("severity")),
        ],
        vec![],
    )
}

fn action_text<T, E>(draw: &mut Paint<'_, T, E>, timeline: bool, plan: Row) -> Result<T, E> {
    let dot = indicator(draw, timeline, &plan)?;
    let severity = draw("Text", &[("children", Field("severity"))], vec![])?;
    let colon = draw("Text", &[("children", Text(": "))], vec![])?;
    let word = draw(
        "span",
        &[("className", Text("sr-only"))],
        vec![severity, colon],
    )?;
    let label = if plan.describe {
        "description"
    } else {
        "label"
    };
    let action = draw("Text", &[("children", Field(label))], vec![])?;
    let mut children = vec![word, action];
    if plan.badge {
        children.push(badge(draw, timeline, plan.severity == Some("danger"))?);
    }
    let class = if timeline {
        "text-[13.5px] text-[color:var(--ink)]"
    } else {
        "inline-flex items-center gap-[9px] text-[color:var(--ink)]"
    };
    if timeline {
        let phrase = draw("span", &[("className", Text(class))], children)?;
        return timeline_entry(draw, dot, phrase);
    }
    children.insert(0, dot);
    let phrase = draw("span", &[("className", Text(class))], children)?;
    draw("td", &[("className", Text(CELL))], vec![phrase])
}

fn timeline_entry<T, E>(draw: &mut Paint<'_, T, E>, dot: T, phrase: T) -> Result<T, E> {
    let by = draw("Text", &[("children", Text("by "))], vec![])?;
    let email = draw("Text", &[("children", Field("actor"))], vec![])?;
    let separator = draw("Text", &[("children", Text(" ·"))], vec![])?;
    let space = draw("Text", &[("children", Text(" "))], vec![])?;
    let time = log_time(draw)?;
    let actor = draw(
        "span",
        &[(
            "className",
            Text("text-[11.5px] text-[color:var(--ink-faint)]"),
        )],
        vec![by, email, separator, space, time],
    )?;
    let details = draw(
        "div",
        &[("className", Text("flex flex-col gap-0.5"))],
        vec![phrase, actor],
    )?;
    draw(
        "li",
        &[
            ("key", Field("id")),
            (
                "className",
                Text(
                    "flex items-start gap-3 border-b border-[var(--hairline)] px-5 py-3 last:border-b-0",
                ),
            ),
        ],
        vec![dot, details],
    )
}
pub fn entry<T, E>(
    level: Option<&str>,
    timeline: bool,
    show_target: bool,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let plan = row(level, timeline, show_target);
    if timeline {
        return action_text(draw, true, plan);
    }
    let time = log_time(draw)?;
    let when = draw(
        "td",
        &[(
            "className",
            Text("px-5 py-3 tabular-nums text-[color:var(--ink-muted)]"),
        )],
        vec![time],
    )?;
    let actor = draw(
        "td",
        &[
            (
                "className",
                Text("px-5 py-3 font-medium text-[color:var(--ink)]"),
            ),
            ("children", Field("actor")),
        ],
        vec![],
    )?;
    let action = action_text(draw, false, plan)?;
    let name = draw("span", &[("children", Field("target"))], vec![])?;
    let kind = draw(
        "span",
        &[
            (
                "className",
                Text(
                    "ml-2 rounded-full bg-[var(--inset)] px-[9px] py-[2.5px] text-[10px] font-bold tracking-[0.06em] text-[color:var(--ink-faint)]",
                ),
            ),
            ("children", Field("kind")),
        ],
        vec![],
    )?;
    let target = draw(
        "td",
        &[("className", Text("px-5 py-3 text-[color:var(--ink-muted)]"))],
        vec![name, kind],
    )?;
    draw(
        "tr",
        &[
            ("key", Field("id")),
            (
                "className",
                Text(
                    "border-b border-[color:var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--screen-2)]",
                ),
            ),
        ],
        vec![when, actor, action, target],
    )
}

#[derive(Debug, PartialEq)]
pub enum Fragment {
    Literal(&'static str),
    Value(&'static str),
    Older,
    Agreement,
}

pub fn detail(view: &Banner) -> Vec<Fragment> {
    use Fragment::*;
    use State::*;
    match view.state {
        Unavailable => vec![Literal(
            "The audit log could not be read to verify its hash chain.",
        )],
        Partial => vec![
            Value("length"),
            Literal(" of "),
            Value("total"),
            Literal(" entries verified; "),
            Older,
            Literal(" older "),
            Agreement,
            Literal(" tamper-evidence."),
        ],
        Verified => vec![
            Literal("All "),
            Value("total"),
            Literal(" "),
            Agreement,
            Literal(" an intact hash chain."),
        ],
        Invalid | Broken => {
            let mut parts = Vec::new();
            if view.state == Invalid {
                parts.push(Literal("A stored entry"));
                if view.located {
                    parts.extend([Literal(" (entry "), Value("entry"), Literal(")")]);
                }
                parts.push(Literal(
                    " is not a well-formed audit record, so the log could not be verified.",
                ));
            } else {
                parts.push(Literal("The hash chain broke"));
                if view.located {
                    parts.extend([Literal(" at entry "), Value("entry")]);
                }
                parts.extend([Literal(": "), Value("reason"), Literal(".")]);
            }
            parts.push(Literal(" The log may have been tampered with."));
            parts
        }
    }
}

pub fn integrity<T, E>(view: &Banner, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let (tone, dot) = match view.state {
        State::Verified => (
            "border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]",
            "bg-[var(--success)]",
        ),
        State::Partial | State::Unavailable => (
            "border-[var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]",
            "bg-[var(--warn)]",
        ),
        State::Broken | State::Invalid => (
            "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]",
            "bg-[var(--danger)]",
        ),
    };
    let marker = draw(
        "span",
        &[
            ("aria-hidden", Flag(true)),
            (
                "className",
                Text(&format!(
                    "mt-1.5 inline-block h-2 w-2 flex-none rounded-full {dot}"
                )),
            ),
        ],
        vec![],
    )?;
    let title = draw(
        "span",
        &[
            ("className", Text("font-medium")),
            ("children", Text(view.title)),
        ],
        vec![],
    )?;
    let line = draw("span", &[("children", Field("detail"))], vec![])?;
    let body = draw(
        "span",
        &[("className", Text("flex flex-col gap-0.5"))],
        vec![title, line],
    )?;
    draw(
        "div",
        &[
            ("role", Text(view.role)),
            (
                "className",
                Text(&format!(
                    "flex items-start gap-3 rounded-2xl border px-4 py-3 text-sm {tone}"
                )),
            ),
        ],
        vec![marker, body],
    )
}
