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

pub struct Record<T> {
    pub back: T,
    pub email: T,
    pub description: Vec<T>,
    pub controls: [T; 2],
    pub lead: T,
    pub consent: (Option<T>, T),
    pub requests: (Option<T>, T),
}

pub fn record<T, E>(
    record: Record<T>,
    mut draw: impl FnMut(&'static str, serde_json::Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let back = draw("div", json!({}), vec![record.back])?;
    let title = draw(
        "h1",
        json!({"className":"text-xl font-semibold text-[color:var(--ink)]"}),
        vec![record.email],
    )?;
    let explanation = draw(
        "p",
        json!({"className":"mt-1 text-sm text-[color:var(--ink-muted)]"}),
        record.description,
    )?;
    let identity = draw("div", json!({}), vec![title, explanation])?;
    let controls = draw(
        "div",
        json!({"className":"flex flex-col items-end gap-2"}),
        record.controls.into(),
    )?;
    let header = draw(
        "header",
        json!({"className":"flex flex-wrap items-start justify-between gap-4"}),
        vec![identity, controls],
    )?;
    let mut parts = vec![back, header];
    for (name, (count, body)) in [
        (
            "Marketing lead and contact submissions",
            (None, record.lead),
        ),
        ("Consent ledger", record.consent),
        ("Rights requests from this address", record.requests),
    ] {
        let heading = draw(
            "h2",
            json!({"className":"text-sm font-semibold text-[color:var(--ink)]","children":name}),
            vec![],
        )?;
        let mut labels = vec![heading];
        if let Some(count) = count {
            labels.push(draw(
                "span",
                json!({"className":"text-xs text-[color:var(--ink-muted)] break-words"}),
                vec![count],
            )?);
        }
        let section_header = draw(
            "header",
            json!({"className":"flex items-baseline gap-2 border-b border-[var(--hairline)] px-4 py-3"}),
            labels,
        )?;
        let content = draw(
            "div",
            json!({"className":"px-4 py-3 text-sm text-[color:var(--ink-muted)]"}),
            vec![body],
        )?;
        parts.push(draw("section",json!({"className":"rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)]"}),vec![section_header,content])?);
    }
    draw(
        "div",
        json!({"className":"space-y-6 p-6 [overflow-wrap:anywhere]"}),
        parts,
    )
}

pub struct RightsRequest<T> {
    pub id: T,
    pub summary: [T; 8],
    pub current: bool,
    pub notes: Option<T>,
}

pub fn rights_history<T, E>(
    requests: Vec<RightsRequest<T>>,
    mut draw: impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let mut entries = Vec::with_capacity(requests.len());
    for request in requests {
        let mut line = Vec::from(request.summary);
        if request.current {
            line.push(draw(
                "span",
                json!({"className":"ml-2 text-xs text-[color:var(--ink-faint)]","children":"(this request)"}),
                None,
                vec![],
            )?);
        }
        if let Some(notes) = request.notes {
            line.push(draw(
                "p",
                json!({"className":"text-xs text-[color:var(--ink-muted)]"}),
                None,
                vec![notes],
            )?);
        }
        entries.push(draw(
            "li",
            json!({"className":"text-sm text-[color:var(--ink-muted)]"}),
            Some(request.id),
            line,
        )?);
    }
    draw("ul", json!({"className":"space-y-2"}), None, entries)
}

pub struct ConsentReceipt<T> {
    pub id: T,
    pub heading: [T; 5],
    pub events: Vec<ConsentEvent<T>>,
}

pub struct ConsentEvent<T> {
    pub key: T,
    pub when: T,
    pub category: T,
    pub decision: (&'static str, &'static str),
    pub source: T,
    pub policy: T,
}

pub fn consent_ledger<T: Copy, E>(
    receipts: Vec<ConsentReceipt<T>>,
    separator: T,
    mut draw: impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let mut records = Vec::with_capacity(receipts.len());
    for receipt in receipts {
        let header = draw(
            "p",
            json!({"className":"text-xs text-[color:var(--ink-muted)]"}),
            None,
            receipt.heading.into(),
        )?;
        let mut events = Vec::with_capacity(receipt.events.len());
        for event in receipt.events {
            let (label, class) = event.decision;
            let decision = draw(
                "span",
                json!({"className":class,"children":label}),
                None,
                vec![],
            )?;
            events.push(draw(
                "li",
                json!({"className":"text-sm text-[color:var(--ink-muted)]"}),
                Some(event.key),
                vec![
                    event.when,
                    separator,
                    event.category,
                    separator,
                    decision,
                    separator,
                    event.source,
                    event.policy,
                ],
            )?);
        }
        let history = draw("ul", json!({"className":"mt-1 space-y-1"}), None, events)?;
        records.push(draw(
            "li",
            json!({}),
            Some(receipt.id),
            vec![header, history],
        )?);
    }
    draw("ul", json!({"className":"space-y-4"}), None, records)
}

pub struct Submission<T> {
    pub id: T,
    pub summary: [T; 4],
    pub subject: Option<T>,
    pub message: T,
}

pub enum Submissions<T> {
    Empty([T; 3]),
    Entries(Vec<Submission<T>>),
}

fn submission_list<T, E>(
    submissions: Submissions<T>,
    draw: &mut impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let entries = match submissions {
        Submissions::Empty(text) => {
            return draw(
                "p",
                json!({"className":"text-sm text-[color:var(--ink-muted)]"}),
                None,
                text.into(),
            );
        }
        Submissions::Entries(entries) => entries,
    };
    let mut list = Vec::with_capacity(entries.len());
    for row in entries {
        let summary = draw(
            "p",
            json!({"className":"text-xs text-[color:var(--ink-muted)]"}),
            None,
            row.summary.into(),
        )?;
        let mut lines = vec![summary];
        if let Some(subject) = row.subject {
            lines.push(draw(
                "p",
                json!({"className":"text-sm font-medium text-[color:var(--ink)]"}),
                None,
                vec![subject],
            )?);
        }
        lines.push(draw(
            "p",
            json!({"className":"whitespace-pre-wrap text-sm text-[color:var(--ink-muted)]"}),
            None,
            vec![row.message],
        )?);
        list.push(draw("li",json!({"className":"rounded-[11px] border border-[var(--hairline)] bg-[var(--inset)] px-3 py-2"}),Some(row.id),lines)?);
    }
    draw("ul", json!({"className":"space-y-3"}), None, list)
}

pub fn contact_record<T, E>(
    fields: [(&'static str, T); 7],
    heading: [T; 3],
    submissions: Submissions<T>,
    mut draw: impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let mut pairs = Vec::with_capacity(fields.len());
    for (name, value) in fields {
        let label = draw(
            "dt",
            json!({"className":"text-xs uppercase tracking-wide text-[color:var(--ink-faint)]","children":name}),
            None,
            vec![],
        )?;
        let data = draw(
            "dd",
            json!({"className":"text-sm text-[color:var(--ink)]"}),
            None,
            vec![value],
        )?;
        pairs.push(draw("div", json!({}), None, vec![label, data])?);
    }
    let details = draw(
        "dl",
        json!({"className":"grid grid-cols-2 gap-3 md:grid-cols-4"}),
        None,
        pairs,
    )?;
    let title = draw(
        "h3",
        json!({"className":"mb-2 text-xs font-semibold uppercase tracking-wide text-[color:var(--ink-faint)]"}),
        None,
        heading.into(),
    )?;
    let list = submission_list(submissions, &mut draw)?;
    let contacts = draw("div", json!({}), None, vec![title, list])?;
    draw(
        "div",
        json!({"className":"space-y-4"}),
        None,
        vec![details, contacts],
    )
}

#[derive(Debug, PartialEq, Eq)]
pub enum RecordSection {
    Unreadable,
    Empty(&'static str),
    Content,
}

pub fn record_section(
    section: &str,
    unreadable: bool,
    missing: bool,
    count: Option<f64>,
) -> RecordSection {
    if unreadable {
        RecordSection::Unreadable
    } else {
        empty_section(section, missing, count).map_or(RecordSection::Content, RecordSection::Empty)
    }
}

pub const UNREADABLE_SECTION: &str = concat!(
    "This section could not be read. The rest of the record below is still complete — ",
    "re-run the export before answering, so nothing held is left out of the reply."
);
