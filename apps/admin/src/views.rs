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
                "className": "p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]",
                "children": "No consent events for this subject.",
            }),
            None,
            vec![],
        );
    }

    let mut titles = Vec::new();
    for label in ["When", "Category", "Decision", "Source", "Policy"] {
        titles.push(element(
            "th",
            json!({
                "className": "px-[18px] py-3 text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
                "children": label,
            }),
            None,
            vec![],
        )?);
    }
    let heading = element(
        "tr",
        json!({"className":"border-b border-[color:var(--hairline)] bg-[var(--screen-2)] text-left"}),
        None,
        titles,
    )?;
    let head = element("thead", json!({}), None, vec![heading])?;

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
            json!({"className": "border-b border-[color:var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--surface-soft)]"}),
            Some(event.id),
            cells,
        )?);
    }
    let body = element("tbody", json!({}), None, rows)?;
    let table = element(
        "table",
        json!({"className": "min-w-[760px] border-collapse"}),
        None,
        vec![head, body],
    )?;
    element(
        "div",
        json!({"className": "overflow-x-auto"}),
        None,
        vec![table],
    )
}
