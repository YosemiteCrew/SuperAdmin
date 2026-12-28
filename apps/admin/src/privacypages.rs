pub const STATS: [(&str, &str); 3] = [("total", "Total"), ("open", "Open"), ("overdue", "Overdue")];

pub fn tone(key: &str, overdue: f64) -> Option<&'static str> {
    match key {
        "open" => Some("blue"),
        "overdue" if overdue > 0.0 => Some("danger"),
        "overdue" => Some("neutral"),
        _ => None,
    }
}

pub fn can_erase(kind: Option<&str>) -> bool {
    kind == Some("erasure")
}

pub fn empty_section(section: &str, is_null: bool, count: Option<f64>) -> Option<&'static str> {
    match section {
        "lead" if is_null => Some("this address is not a marketing lead"),
        "consent" if count == Some(0.0) => Some("no consent decisions are linked to this address"),
        _ => None,
    }
}

pub fn newsletter(subscribed: bool) -> &'static str {
    if subscribed {
        "Subscribed"
    } else {
        "Not subscribed"
    }
}

pub fn consent(granted: bool) -> (&'static str, &'static str) {
    if granted {
        ("granted", "text-[color:var(--avatar-green-ink)]")
    } else {
        ("withdrawn", "text-[color:var(--danger-text)]")
    }
}

#[derive(Debug, PartialEq)]
pub struct Deadline {
    pub days: f64,
    pub tone: &'static str,
}

pub fn deadline<E>(
    status: Option<&str>,
    now: f64,
    mut due_at: impl FnMut() -> Result<f64, E>,
) -> Result<Option<Deadline>, E> {
    if !matches!(status, Some("received" | "in_progress")) {
        return Ok(None);
    }
    let distance = (due_at()? - now) / 86_400_000.0;
    let days = distance.abs().ceil().copysign(distance);
    let deadline = if due_at()? < now {
        Deadline {
            days: days.abs(),
            tone: "overdue",
        }
    } else {
        Deadline {
            days,
            tone: if days <= 7.0 { "soon" } else { "later" },
        }
    };
    Ok(Some(deadline))
}

pub fn register<T, E>(
    values: [T; 3],
    overdue: f64,
    table: T,
    mut draw: impl FnMut(&'static str, serde_json::Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let title = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":"Data requests"
        }),
        vec![],
    )?;
    let description = draw(
        "p",
        json!({
            "className":"text-[13.5px] text-[color:var(--ink-muted)]",
            "children":"Track GDPR data-subject requests (access, erasure, rectification, objection) against the one-month statutory response deadline."
        }),
        vec![],
    )?;
    let header = draw(
        "header",
        json!({"className":"flex flex-col gap-[3px]"}),
        vec![title, description],
    )?;
    let mut cards = Vec::with_capacity(STATS.len());
    for ((key, label), count) in STATS.into_iter().zip(values) {
        let color = tone(key, overdue);
        let danger = color == Some("danger");
        let shell = if danger {
            "rounded-[18px] border border-[var(--danger-border)] bg-[var(--danger-bg-faint)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]"
        } else {
            "rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]"
        };
        let ink = match color {
            Some("blue") => "text-[color:var(--blue-text)]",
            Some("danger") => "text-[color:var(--danger-text)]",
            _ => "text-[color:var(--ink)]",
        };
        let caption = if danger {
            ink
        } else {
            "text-[color:var(--ink-faint)]"
        };
        let label = draw(
            "p",
            json!({
                "className":format!("text-[10.5px] font-bold uppercase tracking-[0.12em] {caption}"),
                "children":label
            }),
            vec![],
        )?;
        let value = draw(
            "p",
            json!({
                "className":format!("text-[26px] font-bold leading-none tracking-[-0.02em] tabular-nums {ink}")
            }),
            vec![count],
        )?;
        cards.push(draw(
            "div",
            json!({"className":format!("{shell} flex flex-col gap-[5px] px-5 py-[14px]")}),
            vec![label, value],
        )?);
    }
    let summary = draw(
        "section",
        json!({"className":"grid grid-cols-1 gap-4 sm:grid-cols-3"}),
        cards,
    )?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        vec![header, summary, table],
    )
}
