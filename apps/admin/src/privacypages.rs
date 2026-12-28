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

pub struct RequestRow<T> {
    pub id: T,
    pub subject: T,
    pub kind: T,
    pub received: T,
    pub deadline: Option<Deadline>,
    pub status: String,
    pub label: T,
    pub control: T,
}

const BADGE: &str = "inline-flex items-center rounded-full border px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em]";
const WARN: &str = "border-[var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]";
const NEUTRAL: &str = "border-[var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]";

fn deadline_props(deadline: Option<Deadline>) -> serde_json::Value {
    use serde_json::json;
    let base = format!("{BADGE} tracking-[0.06em]");
    let Some(Deadline { days, tone }) = deadline else {
        return json!({"className":format!("{base} {NEUTRAL}"),"children":"Closed"});
    };
    let (label, style) = match tone {
        "overdue" => (
            "Overdue by ",
            "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]",
        ),
        "soon" => ("Due in ", WARN),
        _ => ("Due in ", NEUTRAL),
    };
    let unit = if days == 1.0 { "day" } else { "days" };
    let count = if days.is_nan() {
        json!("NaN")
    } else {
        json!(days)
    };
    json!({"className":format!("{base} {style}"),"children":[label,count," ",unit]})
}

fn request_row<T, E>(
    row: RequestRow<T>,
    draw: &mut impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let style = match row.status.as_str() {
        "received" => "border-[var(--blue)]/30 bg-[var(--blue-soft)] text-[color:var(--blue-text)]",
        "in_progress" => WARN,
        "fulfilled" => {
            "border-[var(--avatar-green-ink)]/30 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]"
        }
        "rejected" => NEUTRAL,
        _ => "undefined",
    };
    let deadline = draw("span", deadline_props(row.deadline), None, vec![])?;
    let status = draw(
        "span",
        json!({"className":format!("{BADGE} {style}")}),
        None,
        vec![row.label],
    )?;
    let actions = draw(
        "div",
        json!({"className":"flex justify-end"}),
        None,
        vec![row.control],
    )?;
    let plain = "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-muted)]";
    let short = "px-[18px] py-3";
    let mut cells = Vec::with_capacity(6);
    for (class, child) in [
        (
            "px-[18px] py-3 text-[13.5px] font-semibold text-[color:var(--ink)]",
            row.subject,
        ),
        (plain, row.kind),
        (plain, row.received),
        (short, deadline),
        (short, status),
        (short, actions),
    ] {
        cells.push(draw("td", json!({"className":class}), None, vec![child])?);
    }
    draw(
        "tr",
        json!({"className":"border-b border-[color:var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--surface-soft)]"}),
        Some(row.id),
        cells,
    )
}

fn request_grid<T, E>(
    rows: Vec<RequestRow<T>>,
    draw: &mut impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    if rows.is_empty() {
        return draw(
            "p",
            json!({
                "className":"p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]",
                "children":"No data-subject requests logged yet."
            }),
            None,
            vec![],
        );
    }
    let base = "px-[18px] py-3 text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
    let mut columns = Vec::with_capacity(6);
    for name in [
        "Subject", "Type", "Received", "Deadline", "Status", "Action",
    ] {
        let class = if name == "Action" {
            format!("{base} text-right")
        } else {
            base.to_owned()
        };
        columns.push(draw(
            "th",
            json!({"className":class,"children":name}),
            None,
            vec![],
        )?);
    }
    let title = draw(
        "tr",
        json!({"className":"border-b border-[color:var(--hairline)] bg-[var(--screen-2)] text-left"}),
        None,
        columns,
    )?;
    let head = draw("thead", json!({}), None, vec![title])?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(request_row(row, draw)?);
    }
    let body = draw("tbody", json!({}), None, items)?;
    draw(
        "table",
        json!({"className":"min-w-[900px] border-collapse"}),
        None,
        vec![head, body],
    )
}

pub fn request_table<T, E>(
    form: T,
    rows: Vec<RequestRow<T>>,
    mut draw: impl FnMut(&'static str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    use serde_json::json;
    let content = request_grid(rows, &mut draw)?;
    let note = draw(
        "p",
        json!({
            "className":"border-t border-[var(--hairline)] px-5 py-3 text-[12px] text-[color:var(--ink-faint)]",
            "children":"Open requests sort first, most overdue on top. The clock starts when the request was received, not when it was logged."
        }),
        None,
        vec![],
    )?;
    let card = draw(
        "div",
        json!({"className":"overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)] relative overflow-x-auto"}),
        None,
        vec![content, note],
    )?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        None,
        vec![form, card],
    )
}

pub mod fields {
    pub const TYPES: &[(&str, &str)] = &[
        ("access", "Access"),
        ("erasure", "Erasure"),
        ("rectification", "Rectification"),
        ("objection", "Objection"),
    ];
    pub const STATUSES: &[(&str, &str)] = &[
        ("received", "Received"),
        ("in_progress", "In progress"),
        ("fulfilled", "Fulfilled"),
        ("rejected", "Rejected"),
    ];

    #[derive(Copy, Clone)]
    pub enum RequestField {
        Type,
        Status,
    }

    impl RequestField {
        pub fn name(self) -> &'static str {
            match self {
                Self::Type => "type",
                Self::Status => "status",
            }
        }

        pub fn label(self, raw: &str) -> Option<&'static str> {
            let choices = match self {
                Self::Type => TYPES,
                Self::Status => STATUSES,
            };
            choices
                .iter()
                .find_map(|&(key, label)| (key == raw).then_some(label))
        }
    }

    const FIELD: &str = "h-[38px] rounded-[11px] border-[1.5px] border-[color:var(--hairline)] bg-[var(--field-bg)] px-3 text-[13px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[color:var(--blue)]";
    const LABEL: &str = "text-[11px] font-semibold text-[color:var(--ink-soft)]";

    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    pub enum Prop<T> {
        Text(&'static str, &'static str),
        Bound(&'static str, T),
        Required,
    }
    use Prop::{Bound, Required, Text};

    type Draw<'a, T, E> = dyn FnMut(&'static str, &[Prop<T>], Vec<T>) -> Result<T, E> + 'a;

    fn choices<T, E>(
        options: &[(&'static str, &'static str)],
        draw: &mut Draw<'_, T, E>,
    ) -> Result<Vec<T>, E> {
        options
            .iter()
            .map(|&(key, label)| {
                draw(
                    "option",
                    &[
                        Text("key", key),
                        Text("value", key),
                        Text("children", label),
                    ],
                    vec![],
                )
            })
            .collect()
    }

    fn group<T, E>(
        id: &'static str,
        name: &'static str,
        class: &'static str,
        field: T,
        draw: &mut Draw<'_, T, E>,
    ) -> Result<T, E> {
        let label = draw(
            "label",
            &[
                Text("htmlFor", id),
                Text("className", LABEL),
                Text("children", name),
            ],
            vec![],
        )?;
        draw("div", &[Text("className", class)], vec![label, field])
    }

    pub fn intake<T, E>(
        email: T,
        kind: T,
        latest: T,
        draw: &mut Draw<'_, T, E>,
    ) -> Result<[T; 4], E> {
        let heading = draw(
            "h2",
            &[
                Text(
                    "className",
                    "text-[11.5px] font-bold text-[color:var(--ink)]",
                ),
                Text("children", "Log a data-subject request"),
            ],
            vec![],
        )?;
        let label = draw(
            "label",
            &[
                Text("htmlFor", "dr-email"),
                Text("className", "sr-only"),
                Text("children", "Subject email"),
            ],
            vec![],
        )?;
        let input = draw(
            "input",
            &[
                Text("id", "dr-email"),
                Text("name", "subjectEmail"),
                Text("type", "email"),
                Required,
                Bound("defaultValue", email),
                Text("placeholder", "person@example.com"),
                Text("className", FIELD),
            ],
            vec![],
        )?;
        let email = draw(
            "div",
            &[Text("className", "flex w-[250px] flex-col gap-1")],
            vec![heading, label, input],
        )?;
        let types = choices(TYPES, draw)?;
        let select = draw(
            "select",
            &[
                Text("id", "dr-type"),
                Text("name", "type"),
                Bound("defaultValue", kind),
                Text("className", FIELD),
            ],
            types,
        )?;
        let kind = group(
            "dr-type",
            "Type",
            "flex w-[150px] flex-col gap-1",
            select,
            draw,
        )?;
        let input = draw(
            "input",
            &[
                Text("id", "dr-received-on"),
                Text("name", "receivedOn"),
                Text("type", "date"),
                Bound("max", latest),
                Required,
                Text("className", FIELD),
            ],
            vec![],
        )?;
        let received = group(
            "dr-received-on",
            "Received on",
            "flex w-[155px] flex-col gap-1",
            input,
            draw,
        )?;
        let input = draw(
            "input",
            &[
                Text("id", "dr-notes"),
                Text("name", "notes"),
                Text("placeholder", "Context, verification status, ticket ref…"),
                Text("className", FIELD),
            ],
            vec![],
        )?;
        let notes = group(
            "dr-notes",
            "Notes (optional)",
            "flex min-w-[200px] flex-1 flex-col gap-1",
            input,
            draw,
        )?;
        Ok([email, kind, received, notes])
    }

    pub fn update<T: Copy, E>(
        id: T,
        status: T,
        select_id: T,
        label: [T; 2],
        draw: &mut Draw<'_, T, E>,
    ) -> Result<[T; 4], E> {
        let request = draw(
            "input",
            &[
                Text("type", "hidden"),
                Text("name", "id"),
                Bound("value", id),
            ],
            vec![],
        )?;
        let expected = draw(
            "input",
            &[
                Text("type", "hidden"),
                Text("name", "expectedStatus"),
                Bound("value", status),
            ],
            vec![],
        )?;
        let label = draw(
            "label",
            &[Text("className", "sr-only"), Bound("htmlFor", select_id)],
            label.into(),
        )?;
        let states = choices(STATUSES, draw)?;
        let select = draw(
            "select",
            &[
                Bound("id", select_id),
                Text("name", "status"),
                Bound("defaultValue", status),
                Text(
                    "className",
                    "h-[28px] rounded-full border border-[color:var(--hairline)] bg-[var(--field-bg)] px-3 text-[11.5px] font-semibold text-[color:var(--ink)] outline-none transition-colors focus:border-[color:var(--blue)]",
                ),
            ],
            states,
        )?;
        Ok([request, expected, label, select])
    }
}
