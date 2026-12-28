use serde_json::{Value, json};

pub fn missing_page<T, E>(
    standalone: bool,
    mut element: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = element(
        "h1",
        json!({
            "className": "text-[34px] font-normal tracking-[-0.02em] text-[color:var(--ink)]",
            "style": { "fontFamily": "var(--font-serif-display)" },
            "children": "Page not found",
        }),
        vec![],
    )?;
    let description = element(
        "p",
        json!({
            "className": "max-w-md text-sm leading-[1.65] text-[color:var(--ink-muted)]",
            "children": "There is nothing at this address. It may have been removed, or the link may be mistyped.",
        }),
        vec![],
    )?;
    let link = element(
        "Link",
        json!({
            "href": "/dashboard",
            "className": "mt-1.5 inline-flex h-[42px] items-center rounded-full border border-[color:var(--divider)] px-[22px] text-[13.5px] font-semibold text-[color:var(--ink)] transition-colors hover:border-[color:var(--hairline-hover)] hover:bg-[var(--inset)]",
            "children": "Back to the dashboard",
        }),
        vec![],
    )?;
    let content = element(
        "div",
        json!({ "className": "flex min-h-[60vh] flex-col items-center justify-center gap-4 px-6 text-center" }),
        vec![title, description, link],
    )?;
    if standalone {
        element(
            "main",
            json!({ "id": "main-content", "tabIndex": -1 }),
            vec![content],
        )
    } else {
        Ok(content)
    }
}

const CARD: &str = "rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_4px_12px_var(--sh05)]";

pub fn dashboard_loading<T, E>(
    mut element: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let bar = |size: &str| json!({"className": format!("rounded-full bg-[var(--inset)] {size}")});
    let title = element("div", bar("h-[22px] w-[220px]"), vec![])?;
    let subtitle = element("div", bar("h-[11px] w-[320px]"), vec![])?;
    let header = element(
        "div",
        json!({"className": "flex flex-col gap-2.5"}),
        vec![title, subtitle],
    )?;

    let mut cards = Vec::new();
    for key in [0, 1, 2] {
        let label = element("div", bar("h-[11px] w-24"), vec![])?;
        let value = element("div", bar("h-7 w-20"), vec![])?;
        cards.push(element(
            "div",
            json!({
                "key": key,
                "className": format!("{CARD} flex h-[108px] flex-col justify-center gap-3 p-5"),
            }),
            vec![label, value],
        )?);
    }
    let grid = element(
        "div",
        json!({"className": "grid grid-cols-1 gap-4 sm:grid-cols-3"}),
        cards,
    )?;

    let mut rows = vec![element("div", bar("h-[11px] w-[140px]"), vec![])?];
    for width in ["w-full", "w-[92%]", "w-[96%]", "w-[88%]", "w-[94%]"] {
        let mut props = bar(&format!("h-[15px] {width}"));
        props["key"] = json!(width);
        rows.push(element("div", props, vec![])?);
    }
    let table = element(
        "div",
        json!({"className": format!("{CARD} flex flex-col gap-3 px-5 py-[18px]")}),
        rows,
    )?;
    element(
        "output",
        json!({
            "aria-label": "Loading",
            "className": "flex animate-pulse flex-col gap-5",
        }),
        vec![header, grid, table],
    )
}

pub struct Note<T> {
    pub id: T,
    pub author: T,
    pub time: T,
    pub content: T,
}

pub fn note_history<T, E>(
    notes: Vec<Note<T>>,
    mut element: impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    if notes.is_empty() {
        return element(
            "p",
            json!({
                "className": "p-[18px] text-[13.5px] text-[color:var(--ink-muted)]",
                "children": "No notes yet.",
            }),
            None,
            vec![],
        );
    }

    let mut items = Vec::with_capacity(notes.len());
    for note in notes {
        let author = element(
            "span",
            json!({"className": "text-[12px] font-semibold text-[color:var(--ink-muted)]"}),
            None,
            vec![note.author],
        )?;
        let time = element(
            "span",
            json!({"className": "text-[12px] text-[color:var(--ink-faint)]"}),
            None,
            vec![note.time],
        )?;
        let heading = element(
            "div",
            json!({"className": "mb-1 flex items-center justify-between gap-2"}),
            None,
            vec![author, time],
        )?;
        let content = element(
            "p",
            json!({"className": "whitespace-pre-wrap text-[13.5px] text-[color:var(--ink)]"}),
            None,
            vec![note.content],
        )?;
        items.push(element(
            "li",
            json!({"className": "px-[18px] py-3.5"}),
            Some(note.id),
            vec![heading, content],
        )?);
    }

    element(
        "ul",
        json!({"className": "divide-y divide-[var(--hairline)]"}),
        None,
        items,
    )
}

const CONSENT_HEADER: &str = "px-[18px] py-3 text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
const CONSENT_ROW: &str = "border-b border-[color:var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--surface-soft)]";
const EMPTY_CONSENT: &str = "p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]";

pub const CONSENT_STATES: [(&str, &str, &str); 3] = [
    (
        "granted",
        "Granted",
        "border-[var(--avatar-green-ink)]/30 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]",
    ),
    (
        "withdrawn",
        "Withdrawn",
        "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]",
    ),
    (
        "unset",
        "Not set",
        "border-[var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]",
    ),
];

pub fn consent_badges<T, E>(
    mut element: impl FnMut(&'static str, Value) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    const BADGE: &str = "inline-flex rounded-full border px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em]";
    CONSENT_STATES
        .into_iter()
        .map(|(key, label, style)| {
            let span = element(
                "span",
                json!({
                    "className":format!("{BADGE} {style}"),
                    "children":label
                }),
            )?;
            Ok((key, span))
        })
        .collect()
}

fn consent_head<T, E>(
    titles: [&str; 5],
    last_class: &str,
    element: &mut impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut headings = Vec::with_capacity(titles.len());
    for (index, label) in titles.into_iter().enumerate() {
        let class = if index == titles.len() - 1 {
            last_class
        } else {
            CONSENT_HEADER
        };
        headings.push(element(
            "th",
            json!({"className":class, "children":label}),
            None,
            vec![],
        )?);
    }
    let heading = element(
        "tr",
        json!({"className":"border-b border-[color:var(--hairline)] bg-[var(--screen-2)] text-left"}),
        None,
        headings,
    )?;
    element("thead", json!({}), None, vec![heading])
}

fn consent_table<T, E>(
    class: &str,
    head: T,
    rows: Vec<T>,
    element: &mut impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let body = element("tbody", json!({}), None, rows)?;
    let table = element("table", json!({"className":class}), None, vec![head, body])?;
    element(
        "div",
        json!({"className": "overflow-x-auto"}),
        None,
        vec![table],
    )
}

pub struct ConsentRow<T> {
    pub id: T,
    pub time: T,
    pub category: T,
    pub decision: T,
    pub source: T,
    pub policy: Option<T>,
}

pub fn consent_trail<T, E>(
    events: Vec<ConsentRow<T>>,
    mut element: impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    if crate::consentpages::no_events(events.len() as f64) {
        return element(
            "p",
            json!({
                "className": EMPTY_CONSENT,
                "children": "No consent events for this subject.",
            }),
            None,
            vec![],
        );
    }

    let head = consent_head(
        ["When", "Category", "Decision", "Source", "Policy"],
        CONSENT_HEADER,
        &mut element,
    )?;
    let mut rows = Vec::with_capacity(events.len());
    for event in events {
        let mut cells = Vec::with_capacity(5);
        for (class, content) in [
            (
                "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-muted)] tabular-nums",
                Some(event.time),
            ),
            (
                "px-[18px] py-3 text-[13.5px] font-semibold text-[color:var(--ink)]",
                Some(event.category),
            ),
            ("px-[18px] py-3", Some(event.decision)),
            (
                "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-muted)] capitalize",
                Some(event.source),
            ),
            (
                "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-faint)]",
                event.policy,
            ),
        ] {
            let mut props = json!({"className": class});
            if content.is_none() {
                props["children"] = json!("—");
            }
            cells.push(element("td", props, None, content.into_iter().collect())?);
        }
        rows.push(element(
            "tr",
            json!({"className": CONSENT_ROW}),
            Some(event.id),
            cells,
        )?);
    }
    consent_table("min-w-[760px] border-collapse", head, rows, &mut element)
}

pub struct ConsentSubject<T> {
    pub id: T,
    pub name: T,
    pub reference: Option<T>,
    pub analytics: T,
    pub marketing: T,
    pub updated: T,
    pub history: T,
}

pub enum ConsentResults<T> {
    Empty(T),
    Subjects(Vec<ConsentSubject<T>>),
}

pub struct ConsentRegister<T> {
    pub icon: T,
    pub input: T,
    pub results: ConsentResults<T>,
    pub next: Option<T>,
}

fn subject_table<T, E>(
    results: ConsentResults<T>,
    element: &mut impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let subjects = match results {
        ConsentResults::Empty(message) => {
            return element("p", json!({"className":EMPTY_CONSENT}), None, vec![message]);
        }
        ConsentResults::Subjects(rows) => rows,
    };
    let [analytics, marketing] = crate::consentpages::LABELS;
    let head = consent_head(
        ["Subject", analytics, marketing, "Updated", "Audit trail"],
        &format!("{CONSENT_HEADER} text-right"),
        element,
    )?;
    let mut rows = Vec::with_capacity(subjects.len());
    for subject in subjects {
        let ink = if subject.reference.is_some() {
            "text-[color:var(--ink)]"
        } else {
            "text-[color:var(--ink-faint)]"
        };
        let name = element(
            "span",
            json!({"className":format!("truncate text-[13.5px] font-semibold {ink}")}),
            None,
            vec![subject.name],
        )?;
        let mut props =
            json!({"className":"flex-none font-mono text-[10.5px] text-[color:var(--ink-faint)]"});
        if subject.reference.is_none() {
            props["children"] = json!("anonymous");
        }
        let reference = element("span", props, None, subject.reference.into_iter().collect())?;
        let summary = element(
            "span",
            json!({"className":"flex min-w-0 items-baseline gap-[9px]"}),
            None,
            vec![name, reference],
        )?;
        let mut cells = Vec::with_capacity(5);
        for (class, content) in [
            ("px-[18px] py-3", summary),
            ("px-[18px] py-3", subject.analytics),
            ("px-[18px] py-3", subject.marketing),
            (
                "px-[18px] py-3 text-[13.5px] text-[color:var(--ink-muted)]",
                subject.updated,
            ),
            ("px-[18px] py-3 text-right", subject.history),
        ] {
            cells.push(element(
                "td",
                json!({"className":class}),
                None,
                vec![content],
            )?);
        }
        rows.push(element(
            "tr",
            json!({"className":CONSENT_ROW}),
            Some(subject.id),
            cells,
        )?);
    }
    consent_table("min-w-[880px] border-collapse", head, rows, element)
}

pub fn consent_register<T, E>(
    register: ConsentRegister<T>,
    mut element: impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = element(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":"Consent"
        }),
        None,
        vec![],
    )?;
    let description = element(
        "p",
        json!({
            "className":"text-[13.5px] text-[color:var(--ink-muted)]",
            "children":"The GDPR consent ledger. Every analytics and marketing decision from the web and mobile apps is recorded here; open a subject for the full, append-only audit trail."
        }),
        None,
        vec![],
    )?;
    let header = element(
        "header",
        json!({"className":"flex flex-col gap-[3px]"}),
        None,
        vec![title, description],
    )?;
    let field = element(
        "div",
        json!({"className":"relative w-[380px] max-w-full"}),
        None,
        vec![register.icon, register.input],
    )?;
    let label = element("span", json!({"children":"Search"}), None, vec![])?;
    let submit = element(
        "button",
        json!({
            "type":"submit",
            "className":"yc-primary-button inline-flex h-10 items-center justify-center rounded-full bg-[var(--btn)] px-5 text-[13.5px] font-semibold text-[color:var(--btn-ink)]"
        }),
        None,
        vec![label],
    )?;
    let form = element(
        "form",
        json!({"action":crate::consentpages::REGISTER,"method":"get","className":"flex items-center gap-[10px]"}),
        None,
        vec![field, submit],
    )?;
    let subjects = subject_table(register.results, &mut element)?;
    let footnote = element(
        "p",
        json!({
            "className":"border-t border-[var(--hairline)] px-5 py-3 text-[12px] text-[color:var(--ink-faint)]",
            "children":"Events are never edited or deleted. An anonymous subject is linked to an account the first time it authenticates, and never re-pointed."
        }),
        None,
        vec![],
    )?;
    let card = element(
        "section",
        json!({"className":"overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]"}),
        None,
        vec![subjects, footnote],
    )?;
    let pagination = element(
        "nav",
        json!({
            "className":"flex items-center justify-end text-[12.5px] text-[color:var(--ink-muted)]",
            "aria-label":"Pagination"
        }),
        None,
        register.next.into_iter().collect(),
    )?;
    element(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        None,
        vec![header, form, card, pagination],
    )
}
