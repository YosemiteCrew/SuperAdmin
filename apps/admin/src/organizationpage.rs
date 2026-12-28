use serde::Serialize;
use serde_json::{Value, json};

const TABS: [(&str, &str); 4] = [
    ("all", "All"),
    ("pending", "Pending"),
    ("verified", "Verified"),
    ("suspended", "Suspended"),
];

#[derive(Serialize)]
pub struct Tab {
    pub key: &'static str,
    pub label: &'static str,
    pub active: bool,
    pub suffix: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Navigation<'a> {
    pub active_filter: &'a str,
    pub environment: &'a str,
    pub demo: bool,
    pub keep_status: bool,
    pub keep_environment: bool,
    pub tabs: Vec<Tab>,
    pub row_suffix: String,
    pub environments: std::collections::BTreeMap<&'a str, String>,
}

fn append(out: &mut String, key: &str, value: &str) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    out.push(if out.is_empty() { '?' } else { '&' });
    out.push_str(key);
    out.push('=');
    for byte in value.bytes() {
        match byte {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => {
                out.push(byte as char)
            }
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 15) as usize] as char);
            }
        }
    }
}

pub fn navigation<'a>(
    status: &'a str,
    search: &str,
    demo: &str,
    env: &str,
    environments: &'a [String],
    default: &'a str,
) -> Navigation<'a> {
    let active_filter = crate::organizations::parse_filter(status);
    let environment = environments
        .iter()
        .find(|key| key.as_str() == env)
        .map_or(default, String::as_str);
    let demo = demo == "1";
    let suffix = |filter: &str, term: &str, backend: &str| {
        let mut out = String::new();
        if filter != "all" {
            append(&mut out, "status", filter);
        }
        if !term.is_empty() {
            append(&mut out, "search", term);
        }
        if demo {
            append(&mut out, "demo", "1");
        }
        if backend != default {
            append(&mut out, "env", backend);
        }
        out
    };
    Navigation {
        active_filter,
        environment,
        demo,
        keep_status: active_filter != "all",
        keep_environment: environment != default,
        tabs: TABS
            .into_iter()
            .map(|(key, label)| Tab {
                key,
                label,
                active: key == active_filter,
                suffix: suffix(key, search, environment),
            })
            .collect(),
        row_suffix: suffix("all", "", environment),
        environments: environments
            .iter()
            .map(|key| (key.as_str(), suffix(active_filter, search, key)))
            .collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub failed: bool,
    pub count_label: Option<&'static str>,
    pub banner: Option<&'static str>,
    pub empty_message: &'static str,
    pub no_match: Option<&'static str>,
}

pub fn view(failed: bool, total: f64, pending: f64, matches: f64) -> View {
    let populated = !failed && total != 0.0;
    View {
        failed,
        count_label: populated.then_some(if total == 1.0 {
            "business"
        } else {
            "businesses"
        }),
        banner: (populated && pending > 0.0).then_some(if pending == 1.0 {
            "business is"
        } else {
            "businesses are"
        }),
        empty_message: "No organizations yet.",
        no_match: (populated && matches == 0.0).then_some("No organizations match these filters."),
    }
}

type Paint<'a, T, E> = dyn FnMut(&'static str, Value, Vec<T>) -> Result<T, E> + 'a;

pub struct DirectoryTab<T> {
    pub key: String,
    pub active: bool,
    pub suffix: String,
    pub label: T,
    pub count: T,
}

pub struct Directory<T> {
    pub total: usize,
    pub pending: usize,
    pub matches: usize,
    pub error: Option<T>,
    pub environments: T,
    pub hourglass: T,
    pub business: T,
    pub tabs: Vec<DirectoryTab<T>>,
    pub status: Option<String>,
    pub demo: bool,
    pub environment: Option<String>,
    pub search: T,
    pub table: T,
}

fn display_font() -> Value {
    json!({"fontFamily":"var(--font-serif-display)", "fontWeight":400})
}

fn title<T, E>(total: usize, label: Option<&str>, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let mut heading = vec![draw("Text", json!("Organizations"), vec![])?];
    if let Some(label) = label {
        let count = draw("Text", json!(total), vec![])?;
        let space = draw("Text", json!(" "), vec![])?;
        let name = draw("Text", json!(label), vec![])?;
        heading.push(draw(
            "span",
            json!({"className":"text-[16px] italic text-[color:var(--ink-faint)]"}),
            vec![count, space, name],
        )?);
    }
    let heading = draw(
        "h1",
        json!({
            "className":"flex items-baseline gap-3 text-[26px] tracking-[-0.015em] text-[color:var(--ink)]",
            "style":display_font()
        }),
        heading,
    )?;
    let detail = draw(
        "p",
        json!({
            "className":"text-[13.5px] text-[color:var(--ink-muted)]",
            "children":"Review and verify pet businesses before they become visible to pet parents."
        }),
        vec![],
    )?;
    draw(
        "header",
        json!({"className":"flex flex-col gap-[3px]"}),
        vec![heading, detail],
    )
}

fn pending_notice<T, E>(
    icon: T,
    pending: usize,
    label: &str,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let number = draw("Text", json!(pending), vec![])?;
    let gap = draw("Text", json!(" "), vec![])?;
    let name = draw("Text", json!(label), vec![])?;
    let suffix = draw("Text", json!(" awaiting verification"), vec![])?;
    let amount = draw(
        "span",
        json!({"className":"font-bold"}),
        vec![number, gap, name, suffix],
    )?;
    let note = draw(
        "span",
        json!({"children":"— verify to make them visible to pet parents."}),
        vec![],
    )?;
    let text = draw("span", Value::Null, vec![amount, note])?;
    draw(
        "div",
        json!({"className":"flex items-center gap-3 rounded-[14px] border border-[var(--warn-border)] bg-[var(--warn-bg)] px-[18px] py-3 text-[13.5px] text-[color:var(--warn-text)]"}),
        vec![icon, text],
    )
}

fn notice<T, E>(icon: T, message: T, failed: bool, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let mark = draw(
        "span",
        json!({"className":"flex h-[52px] w-[52px] items-center justify-center rounded-2xl bg-[var(--nav-active-bg)] text-[color:var(--nav-active)]"}),
        vec![icon],
    )?;
    let style = if failed {
        json!({"className":"max-w-[520px] text-[13px] leading-[1.6] text-balance text-[color:var(--ink-muted)]"})
    } else {
        json!({"className":"text-[18px] tracking-[-0.01em] text-[color:var(--ink)]","style":display_font()})
    };
    let label = draw("span", style, vec![message])?;
    draw(
        "div",
        json!({"className":"flex flex-col items-center gap-[10px] rounded-[18px] border border-dashed border-[var(--divider)] bg-[var(--screen)] px-10 py-[38px] text-center"}),
        vec![mark, label],
    )
}

fn status_link<T, E>(tab: DirectoryTab<T>, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let (link, ink) = if tab.active {
        (
            "border-[var(--btn)] bg-[var(--btn)] px-4 text-[13px] font-semibold text-[color:var(--btn-ink)]",
            "text-[color:var(--btn-ink)]",
        )
    } else {
        (
            "border-[var(--divider)] px-4 text-[13px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:border-[var(--hairline-hover)] hover:bg-[var(--screen-2)]",
            "text-[color:var(--ink-faint)]",
        )
    };
    let count = draw(
        "span",
        json!({"className":format!("tabular-nums font-normal {ink}")}),
        vec![tab.count],
    )?;
    let mut attrs = json!({
        "key":tab.key,
        "href":format!("/organizations{}",tab.suffix),
        "className":format!("inline-flex h-9 items-center gap-[7px] rounded-full border {link}"),
    });
    if tab.active {
        attrs["aria-current"] = json!("page");
    }
    draw("Link", attrs, vec![tab.label, count])
}

fn controls<T, E>(
    tabs: Vec<DirectoryTab<T>>,
    status: Option<String>,
    demo: bool,
    environment: Option<String>,
    search: T,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let links = tabs
        .into_iter()
        .map(|tab| status_link(tab, draw))
        .collect::<Result<_, _>>()?;
    let filters = draw("div", json!({"className":"flex flex-wrap gap-2"}), links)?;
    let fields = [
        ("status", status.as_deref()),
        ("demo", demo.then_some("1")),
        ("env", environment.as_deref()),
    ];
    let mut inputs = Vec::new();
    for (name, value) in fields {
        if let Some(value) = value {
            inputs.push(draw(
                "input",
                json!({"type":"hidden","name":name,"value":value}),
                vec![],
            )?);
        }
    }
    inputs.push(search);
    let form = draw(
        "form",
        json!({"action":"/organizations","method":"get","className":"flex items-center gap-2"}),
        inputs,
    )?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between"}),
        vec![filters, form],
    )
}

pub fn directory<T, E>(
    page: Directory<T>,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let plan = view(
        page.error.is_some(),
        page.total as f64,
        page.pending as f64,
        page.matches as f64,
    );
    let mut children = vec![
        title(page.total, plan.count_label, &mut draw)?,
        page.environments,
    ];
    if let Some(label) = plan.banner {
        children.push(pending_notice(
            page.hourglass,
            page.pending,
            label,
            &mut draw,
        )?);
    }
    let body = if let Some(error) = page.error {
        notice(page.business, error, true, &mut draw)?
    } else if plan.count_label.is_none() {
        let message = draw("Text", json!(plan.empty_message), vec![])?;
        notice(page.business, message, false, &mut draw)?
    } else {
        let options = controls(
            page.tabs,
            page.status,
            page.demo,
            page.environment,
            page.search,
            &mut draw,
        )?;
        let results = if let Some(text) = plan.no_match {
            let message = draw("Text", json!(text), vec![])?;
            notice(page.business, message, false, &mut draw)?
        } else {
            page.table
        };
        draw(
            "div",
            json!({"className":"flex flex-col gap-4"}),
            vec![options, results],
        )?
    };
    children.push(body);
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        children,
    )
}

type PaintRow<'a, T, E> = dyn FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E> + 'a;

pub struct BusinessLine<T> {
    pub key: T,
    pub avatar: T,
    pub link: T,
    pub kind: T,
    pub badge: T,
    pub members: T,
    pub created: T,
    pub actions: T,
}

const BASIC_CELL: &str = "px-5 py-4";
const RIGHT: &str = "px-5 py-3 text-right";
const NORMAL: &str = "px-5 py-3";

fn table_head<T, E>(draw: &mut PaintRow<'_, T, E>) -> Result<T, E> {
    let labels = [
        ("Name", NORMAL),
        ("Type", NORMAL),
        ("Status", NORMAL),
        ("Members", RIGHT),
        ("Created", NORMAL),
        ("Actions", RIGHT),
    ];
    let headings = labels
        .into_iter()
        .map(|(text, class)| {
            draw(
                "th",
                json!({"className":class,"children":text}),
                None,
                vec![],
            )
        })
        .collect::<Result<_, _>>()?;
    let row = draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] text-left text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]"}),
        None,
        headings,
    )?;
    draw("thead", Value::Null, None, vec![row])
}

fn table_entry<T, E>(row: BusinessLine<T>, draw: &mut PaintRow<'_, T, E>) -> Result<T, E> {
    let identity = draw(
        "span",
        json!({"className":"flex min-w-0 items-center gap-3"}),
        None,
        vec![row.avatar, row.link],
    )?;
    let values = [
        (BASIC_CELL, identity),
        (
            "px-5 py-4 capitalize text-[color:var(--ink-muted)]",
            row.kind,
        ),
        (BASIC_CELL, row.badge),
        (
            "px-5 py-4 text-right tabular-nums text-[color:var(--ink-muted)]",
            row.members,
        ),
        ("px-5 py-4 text-[color:var(--ink-muted)]", row.created),
        (BASIC_CELL, row.actions),
    ];
    let mut cells = Vec::with_capacity(values.len());
    for (class, field) in values {
        cells.push(draw("td", json!({"className":class}), None, vec![field])?);
    }
    draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] transition-colors last:border-b-0 hover:bg-[var(--screen-2)]/60"}),
        Some(row.key),
        cells,
    )
}

pub fn table<T, E>(
    rows: Vec<BusinessLine<T>>,
    mut draw: impl FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let head = table_head(&mut draw)?;
    let records = rows
        .into_iter()
        .map(|row| table_entry(row, &mut draw))
        .collect::<Result<_, _>>()?;
    let body = draw("tbody", Value::Null, None, records)?;
    let table = draw(
        "table",
        json!({"className":"min-w-[760px] border-collapse text-[13.5px]"}),
        None,
        vec![head, body],
    )?;
    draw(
        "section",
        json!({"className":"overflow-x-auto rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]"}),
        None,
        vec![table],
    )
}
