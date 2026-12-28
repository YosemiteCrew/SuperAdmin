use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Expired,
    Revoked,
    Used,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
    pub label: &'static str,
    pub can_revoke: bool,
    pub closed_message: Option<&'static str>,
}

pub fn presentation(status: Status) -> Presentation {
    let (label, closed_message) = match status {
        Status::Pending => ("Pending", None),
        Status::Expired => (
            "Expired",
            Some("This invite link has expired. Ask a super-admin to generate a new one."),
        ),
        Status::Revoked => ("Revoked", Some("This invite link has been revoked.")),
        Status::Used => ("Used", Some("This invite has already been accepted.")),
    };
    Presentation {
        label,
        can_revoke: matches!(status, Status::Pending),
        closed_message,
    }
}

pub fn status<C, E>(
    context: &mut C,
    recorded: impl Fn(&mut C, &'static str) -> Result<bool, E>,
    timing: impl FnOnce(&mut C) -> Result<(f64, f64), E>,
) -> Result<Status, E> {
    if recorded(context, "revokedAt")? {
        return Ok(Status::Revoked);
    }
    if recorded(context, "usedAt")? {
        return Ok(Status::Used);
    }
    let (now, expires_at) = timing(context)?;
    Ok(if now > expires_at {
        Status::Expired
    } else {
        Status::Pending
    })
}

fn status_class(status: Status) -> &'static str {
    match status {
        Status::Pending => {
            "border border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]"
        }
        Status::Used => {
            "border border-[var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]"
        }
        Status::Expired => {
            "border border-[var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]"
        }
        Status::Revoked => {
            "border border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]"
        }
    }
}

pub fn entry<T, E>(
    status: Status,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let details = presentation(status);
    let muted = "px-5 py-3 text-[13.5px] text-[color:var(--ink-muted)]";
    let mut cells = Vec::with_capacity(5);
    for (field, style) in [
        (
            "Email",
            "px-5 py-3 text-[13.5px] font-semibold text-[color:var(--ink)]",
        ),
        ("Creator", muted),
        ("Expiry", muted),
    ] {
        let value = draw(field, json!({}), vec![])?;
        cells.push(draw("td", json!({"className":style}), vec![value])?);
    }
    let tone = status_class(status);
    let badge = draw(
        "span",
        json!({
            "className":format!("inline-flex rounded-full px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] {tone}"),
            "children":details.label,
        }),
        vec![],
    )?;
    cells.push(draw("td", json!({"className":"px-5 py-3"}), vec![badge])?);
    let action = if details.can_revoke {
        let button = draw(
            "button",
            json!({
                "type":"submit",
                "className":"inline-flex h-7 items-center justify-center rounded-full border border-[var(--danger-border)] px-[13px] text-[11.5px] font-semibold text-[color:var(--danger-text)] transition-colors hover:bg-[var(--danger-bg)]",
                "children":"Revoke",
            }),
            vec![],
        )?;
        draw("Revoke", json!({}), vec![button])?
    } else {
        draw(
            "Recipient",
            json!({"className":"block truncate text-[12px] text-[color:var(--ink-faint)]"}),
            vec![],
        )?
    };
    cells.push(draw(
        "td",
        json!({"className":"px-5 py-3 text-right"}),
        vec![action],
    )?);
    draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--surface-soft)]"}),
        cells,
    )
}

fn table<T, E>(
    rows: T,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut columns = Vec::with_capacity(5);
    for width in [
        "w-[1.7fr]",
        "w-[1.5fr]",
        "w-[1.1fr]",
        "w-[1fr]",
        "w-[1.4fr]",
    ] {
        columns.push(draw("col", json!({"className":width}), vec![])?);
    }
    let columns = draw("colgroup", json!({}), columns)?;
    let mut labels = Vec::with_capacity(5);
    let style = "px-5 py-3 text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
    for (text, align) in [
        ("Email", ""),
        ("Created by", ""),
        ("Expires", ""),
        ("Status", ""),
        ("Used by / Action", " text-right"),
    ] {
        labels.push(draw(
            "th",
            json!({"className":format!("{style}{align}"), "children":text}),
            vec![],
        )?);
    }
    let headings = draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] text-left"}),
        labels,
    )?;
    let head = draw("thead", json!({}), vec![headings])?;
    let body = draw("tbody", json!({}), vec![rows])?;
    let table = draw(
        "table",
        json!({"className":"min-w-[760px] table-fixed border-collapse"}),
        vec![columns, head, body],
    )?;
    draw("div", json!({"className":"overflow-x-auto"}), vec![table])
}

pub fn register<T, E>(
    form: T,
    rows: Option<T>,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":"Invites"
        }),
        vec![],
    )?;
    let intro = draw(
        "p",
        json!({
            "className":"text-[13.5px] text-[color:var(--ink-muted)]",
            "children":"Generate time-limited links to onboard new super-admins."
        }),
        vec![],
    )?;
    let header = draw(
        "header",
        json!({"className":"flex flex-col gap-1"}),
        vec![title, intro],
    )?;
    let label = draw(
        "h2",
        json!({
            "className":"text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
            "children":"All invites"
        }),
        vec![],
    )?;
    let heading = draw(
        "div",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[10px]"}),
        vec![label],
    )?;
    let contents = match rows {
        Some(rows) => table(rows, &mut draw)?,
        None => draw(
            "p",
            json!({
                "className":"p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]",
                "children":"No invites yet.",
            }),
            vec![],
        )?,
    };
    let footer = draw(
        "p",
        json!({
            "className":"border-t border-[var(--hairline)] px-5 py-3 text-[12px] text-[color:var(--ink-faint)]",
            "children":format!("The {} most-recent invites are kept. Every generate, accept, and revoke lands in the audit log.",crate::invitations::CAP)
        }),
        vec![],
    )?;
    let section = draw(
        "section",
        json!({
            "className":"overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
        }),
        vec![heading, contents, footer],
    )?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        vec![header, form, section],
    )
}

fn notice<T, E>(
    title: &str,
    message: &str,
    capitalize: bool,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let extra = if capitalize { " capitalize" } else { "" };
    let label = draw(
        "p",
        json!({
            "className":format!("font-[family-name:var(--font-serif-display)] text-[20px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]{extra}"),
            "children":title
        }),
        vec![],
    )?;
    let message = draw(
        "p",
        json!({"className":LETTER_COPY,"children":message}),
        vec![],
    )?;
    draw(
        "div",
        json!({"className":format!("{LETTER_FRAME} p-8 text-center {LETTER_CARD}")}),
        vec![label, message],
    )
}

const LETTER_CARD: &str = "rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";
const LETTER_FRAME: &str = "mx-auto mt-12 max-w-md";
const LETTER_COPY: &str = "mt-2 text-[13.5px] text-[color:var(--ink-muted)]";

pub fn letter<T, E>(
    status: Option<Status>,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let Some(status) = status else {
        return notice(
            "Invite not found",
            "This link is invalid or has already been used.",
            false,
            &mut draw,
        );
    };
    let view = presentation(status);
    if let Some(reason) = view.closed_message {
        return notice(&view.label.to_ascii_lowercase(), reason, true, &mut draw);
    }

    let heading = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":"You're invited"
        }),
        vec![],
    )?;
    let emphasis = json!({"className":"font-semibold text-[color:var(--ink)]"});
    let description = vec![
        draw("Creator", emphasis.clone(), vec![])?,
        draw("Text", json!({"children":" "}), vec![])?,
        draw("Text", json!({"children":"has invited"}), vec![])?,
        draw("Text", json!({"children":" "}), vec![])?,
        draw("Email", emphasis, vec![])?,
        draw(
            "Text",
            json!({"children":" to become a Super Admin."}),
            vec![],
        )?,
    ];
    let description = draw("p", json!({"className":LETTER_COPY}), description)?;
    let expiry = vec![
        draw("Text", json!({"children":"This link expires "}), vec![])?,
        draw("Expiry", json!({}), vec![])?,
        draw("Text", json!({"children":"."}), vec![])?,
    ];
    let expiry = draw(
        "p",
        json!({"className":"mt-1 text-[12px] text-[color:var(--ink-faint)]"}),
        expiry,
    )?;
    let button = draw("Accept", json!({}), vec![])?;
    let card = draw(
        "div",
        json!({"className":format!("p-8 {LETTER_CARD}")}),
        vec![heading, description, expiry, button],
    )?;
    let help = draw(
        "p",
        json!({
            "className":"mt-4 text-center text-[12px] text-[color:var(--ink-faint)]",
            "children":"Sign in with the invited email address. Accepting grants super-admin privileges to that account."
        }),
        vec![],
    )?;
    draw("div", json!({"className":LETTER_FRAME}), vec![card, help])
}
