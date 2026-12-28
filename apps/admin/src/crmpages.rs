use crate::dashboard::{CARD, PANEL_LABEL};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub label: &'static str,
    pub connected: bool,
    pub connected_label: &'static str,
}

#[derive(Serialize)]
pub struct Link {
    pub href: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub plunk: Connection,
    pub discord: Connection,
    pub discord_fallback: &'static str,
    pub compose: Link,
    pub configure: Link,
}

pub fn overview(plunk: bool, discord: bool) -> Overview {
    Overview {
        plunk: Connection {
            label: "Plunk",
            connected: plunk,
            connected_label: "Configured",
        },
        discord: Connection {
            label: "Discord",
            connected: discord,
            connected_label: "Connected",
        },
        discord_fallback: if discord {
            "Webhook active"
        } else {
            "No webhook configured"
        },
        compose: Link {
            href: "/crm/compose",
            title: "Send campaign",
            description: "Compose and send via Plunk",
        },
        configure: Link {
            href: "/crm/discord",
            title: "Discord",
            description: "Configure webhook and broadcast",
        },
    }
}

pub fn show_failures(count: f64) -> bool {
    count > 0.0
}

#[derive(Serialize)]
pub struct Tab<'a> {
    pub key: &'a str,
    pub href: String,
    pub active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue<'a> {
    pub status: Option<&'a str>,
    pub next_prefix: String,
    pub tabs: Vec<Tab<'a>>,
}

pub fn queue<'a>(statuses: &'a [String], input: Option<&str>) -> Queue<'a> {
    let keys: Vec<_> = statuses
        .iter()
        .map(String::as_str)
        .filter(|&key| key != "spam")
        .chain(["all", "spam"])
        .collect();
    let selected = keys
        .iter()
        .copied()
        .find(|&key| Some(key) == input)
        .unwrap_or("new");
    let status = (selected != "all").then_some(selected);
    let query = status
        .map(|key| format!("status={key}&"))
        .unwrap_or_default();
    let tabs = keys
        .into_iter()
        .map(|key| Tab {
            key,
            active: key == selected,
            href: if key == "new" {
                "/crm/requests".into()
            } else {
                format!("/crm/requests?status={key}")
            },
        })
        .collect();
    Queue {
        status,
        next_prefix: format!("/crm/requests?{query}cursor="),
        tabs,
    }
}

/// Positions are UTF-16 offsets. A single word takes the original prefix,
/// including any leading separators.
pub fn initials(mask: &str) -> Vec<usize> {
    let mut start = true;
    let mut offsets = Vec::new();
    for (i, unit) in mask.encode_utf16().enumerate() {
        if unit != u16::from(b'x') {
            start = true;
        } else if start {
            offsets.push(i);
            if offsets.len() == 2 {
                return offsets;
            }
            start = false;
        }
    }
    (0..mask.encode_utf16().take(2).count()).collect()
}

pub fn avatar(points: &[u32], colors: u32) -> u32 {
    let hash = points
        .iter()
        .fold(0_u64, |sum, &point| (sum + u64::from(point)) % 255);
    hash as u32 % colors.max(1)
}

pub fn empty_message(list: &str, size: f64) -> Option<&'static str> {
    match (list, size) {
        ("campaigns", 0.0) => Some("No campaigns sent yet."),
        ("requests", 0.0) => Some("No contact requests here yet."),
        _ => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub color: u32,
    pub account_prefix: &'static str,
    pub prospect: &'static str,
    pub subscribed: &'static str,
    pub unsubscribed: &'static str,
}

pub fn card(points: &[u32], colors: u32) -> Card {
    Card {
        color: avatar(points, colors),
        account_prefix: "/users/",
        prospect: "Prospect (no account yet)",
        subscribed: "Newsletter opt-in",
        unsubscribed: "No newsletter consent",
    }
}

const PANELS: &str = "grid grid-cols-1 gap-4 sm:grid-cols-2";
const MUTED: &str = "text-[13.5px] text-[color:var(--ink-muted)]";
const CELL: &str = "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-muted)]";

fn campaign_header<T, E>(
    href: &str,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":"CRM"
        }),
        vec![],
    )?;
    let hint = draw(
        "p",
        json!({"className":MUTED,"children":"Send campaigns via Plunk and post to Discord."}),
        vec![],
    )?;
    let heading = draw(
        "div",
        json!({"className":"flex flex-col gap-[3px]"}),
        vec![title, hint],
    )?;
    let sync = draw("Sync", json!({}), vec![])?;
    let label = draw("span", json!({"children":"New campaign"}), vec![])?;
    let link = draw(
        "Link",
        json!({
            "href":href,
            "className":"yc-primary-button inline-flex h-10 items-center justify-center rounded-full bg-[var(--btn)] px-5 text-[13.5px] font-semibold text-[color:var(--btn-ink)]"
        }),
        vec![label],
    )?;
    let actions = draw(
        "div",
        json!({"className":"flex items-start gap-[10px]"}),
        vec![sync, link],
    )?;
    draw(
        "header",
        json!({"className":"flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between"}),
        vec![heading, actions],
    )
}

fn connection<T, E>(
    info: &Connection,
    fallback: Option<&str>,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mail = fallback.is_none();
    let icon = draw(if mail { "Mail" } else { "Discord" }, json!({}), vec![])?;
    let tile = draw(
        "span",
        json!({
            "aria-hidden":true,
            "className":"flex h-[30px] w-[30px] flex-none items-center justify-center rounded-[10px] bg-[var(--nav-active-bg)] text-[15px] text-[color:var(--nav-active)]"
        }),
        vec![icon],
    )?;
    let name = draw("Text", json!(info.label), vec![])?;
    let label = draw(
        "span",
        json!({"className":"flex items-center gap-[9px] text-[13.5px] font-bold text-[color:var(--ink)]"}),
        vec![tile, name],
    )?;
    let colors = if info.connected {
        "border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]"
    } else {
        "border-[color:var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]"
    };
    let badge = draw(
        "span",
        json!({
            "className":format!("inline-flex flex-none rounded-full border px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] {colors}"),
            "children":if info.connected {info.connected_label} else {"Not set"}
        }),
        vec![],
    )?;
    let heading = draw(
        "div",
        json!({"className":"flex items-center justify-between gap-3"}),
        vec![label, badge],
    )?;
    let face = if mail { "font-mono" } else { "" };
    let detail = draw(
        if mail { "Endpoint" } else { "Channel" },
        json!({
            "className":format!("truncate text-[12px] text-[color:var(--ink-faint)] {face}"),
            "title":fallback
        }),
        vec![],
    )?;
    draw(
        "div",
        json!({"className":format!("{CARD} flex flex-col gap-[6px] px-5 py-4")}),
        vec![heading, detail],
    )
}

fn quick_link<T, E>(
    link: &Link,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "p",
        json!({"className":"text-[13.5px] font-semibold text-[color:var(--ink)]","children":link.title}),
        vec![],
    )?;
    let detail = draw(
        "p",
        json!({"className":"text-[12.5px] text-[color:var(--ink-muted)]","children":link.description}),
        vec![],
    )?;
    draw(
        "Link",
        json!({"href":link.href,"className":format!("{CARD} flex flex-col gap-[3px] px-[22px] py-[18px] transition-colors hover:bg-[var(--surface-soft)]")}),
        vec![title, detail],
    )
}

fn campaign_table<T, E>(
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut columns = Vec::with_capacity(5);
    for title in ["Subject", "Audience", "Sent", "Date", "By"] {
        columns.push(draw(
            "th",
            json!({"className":format!("px-[18px] py-3 {PANEL_LABEL}"),"children":title}),
            vec![],
        )?);
    }
    let row = draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] text-left"}),
        columns,
    )?;
    let head = draw("thead", json!({}), vec![row])?;
    let body = draw("tbody", json!({}), vec![])?;
    let table = draw(
        "table",
        json!({"className":"min-w-[700px] border-collapse"}),
        vec![head, body],
    )?;
    draw("div", json!({"className":"overflow-x-auto"}), vec![table])
}

pub fn campaigns<T, E>(
    mail: bool,
    chat: bool,
    size: f64,
    limit: &str,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let view = overview(mail, chat);
    let header = campaign_header(view.compose.href, &mut draw)?;
    let plunk = connection(&view.plunk, None, &mut draw)?;
    let discord = connection(&view.discord, Some(view.discord_fallback), &mut draw)?;
    let status = draw("section", json!({"className":PANELS}), vec![plunk, discord])?;
    let compose = quick_link(&view.compose, &mut draw)?;
    let configure = quick_link(&view.configure, &mut draw)?;
    let links = draw(
        "section",
        json!({"className":PANELS}),
        vec![compose, configure],
    )?;
    let title = draw(
        "h2",
        json!({"className":PANEL_LABEL,"children":"Recent campaigns"}),
        vec![],
    )?;
    let heading = draw(
        "div",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-3"}),
        vec![title],
    )?;
    let content = if let Some(empty) = empty_message("campaigns", size) {
        draw(
            "p",
            json!({"className":"p-5 text-[13.5px] text-[color:var(--ink-faint)]","children":empty}),
            vec![],
        )?
    } else {
        campaign_table(&mut draw)?
    };
    let footer = draw(
        "p",
        json!({
            "className":"border-t border-[var(--hairline)] px-5 py-3 text-[12px] text-[color:var(--ink-faint)]",
            "children":format!("Last {limit} campaigns are kept. Plunk handles unsubscribe links and suppression.")
        }),
        vec![],
    )?;
    let history = draw(
        "section",
        json!({"className":format!("{CARD} overflow-hidden")}),
        vec![heading, content, footer],
    )?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        vec![header, status, links, history],
    )
}

pub struct CampaignLine<T> {
    pub subject: T,
    pub audience: T,
    pub sent: T,
    pub failures: Option<T>,
    pub when: T,
    pub sender: T,
}

pub fn campaign_line<T, E>(
    data: CampaignLine<T>,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let subject = draw(
        "td",
        json!({"className":"px-[18px] py-3 text-[13.5px] font-semibold text-[color:var(--ink)]"}),
        vec![data.subject],
    )?;
    let audience = draw(
        "td",
        json!({"className":format!("{CELL} capitalize")}),
        vec![data.audience],
    )?;
    let mut counts = vec![data.sent];
    if let Some(number) = data.failures {
        let start = draw("Text", json!("("), vec![])?;
        let end = draw("Text", json!(" failed)"), vec![])?;
        counts.push(draw(
            "span",
            json!({"className":"ml-1 text-[11.5px] font-semibold text-[color:var(--danger-text)]"}),
            vec![start, number, end],
        )?);
    }
    let sent = draw(
        "td",
        json!({"className":format!("{CELL} tabular-nums")}),
        counts,
    )?;
    let date = draw("td", json!({"className":CELL}), vec![data.when])?;
    let sender = draw("td", json!({"className":CELL}), vec![data.sender])?;
    draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--surface-soft)]"}),
        vec![subject, audience, sent, date, sender],
    )
}
