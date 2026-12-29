use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

const CAP: usize = 100;
const DAYS: usize = 7;
const EMPTY: &str = "—";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fetch {
    pub tenant_id: &'static str,
    pub limit: usize,
    pub recent: usize,
    pub audit: usize,
    pub demo: bool,
    pub missing_email: &'static str,
}

pub fn fetch() -> Fetch {
    Fetch {
        tenant_id: "public",
        limit: CAP,
        recent: 5,
        audit: 8,
        demo: false,
        missing_email: EMPTY,
    }
}

#[derive(Serialize)]
pub struct Stat {
    pub value: String,
    pub hint: &'static str,
}

pub fn approvals(count: Option<usize>) -> Stat {
    match count {
        None => Stat {
            value: EMPTY.into(),
            hint: "Could not reach the platform backend",
        },
        Some(n) => Stat {
            value: n.to_string(),
            hint: if n == 0 {
                "Queue is clear"
            } else {
                "Review queue →"
            },
        },
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Signups {
    pub label: String,
    pub value: String,
    pub empty: bool,
}

pub fn sample_hint(fetched: usize) -> Option<String> {
    (fetched == CAP).then(|| format!("Sampled from the {CAP} newest users"))
}

pub fn signups(now: f64, joined: &[f64], fetched: usize, recent: usize) -> Signups {
    let cutoff = now - (DAYS * 86_400_000) as f64;
    let count = joined.iter().filter(|&&ms| ms >= cutoff).count();
    Signups {
        label: format!("New in last {DAYS} days"),
        value: if fetched == CAP && count == CAP {
            format!("{CAP}+")
        } else {
            count.to_string()
        },
        empty: recent == 0,
    }
}

#[derive(Serialize)]
pub struct Latest {
    pub placeholder: &'static str,
    pub relative: bool,
    pub hint: bool,
}

pub fn latest(ms: Option<f64>) -> Latest {
    Latest {
        placeholder: EMPTY,
        relative: ms.is_some_and(|x| x != 0.0 && !x.is_nan()),
        hint: ms.is_some(),
    }
}

pub fn relative(now: f64, ms: f64) -> Option<String> {
    let minutes = ((now - ms) / 60_000.0).floor();
    if minutes < 1.0 {
        return Some("just now".into());
    }
    if minutes < 60.0 {
        return Some(format!("{minutes} min ago"));
    }
    let hours = (minutes / 60.0).floor();
    if hours < 24.0 {
        return Some(format!("{hours} hr ago"));
    }
    let days = (hours / 24.0).floor();
    (days < DAYS as f64).then(|| format!("{days} day{} ago", if days == 1.0 { "" } else { "s" }))
}

pub fn initials(email: &[u16]) -> String {
    let mut parts = email
        .split(|&unit| unit == u16::from(b'@'))
        .next()
        .unwrap_or_default()
        .split(|&unit| !u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphanumeric()))
        .filter(|part| !part.is_empty());
    let Some(first) = parts.next() else {
        return "?".into();
    };
    let second = parts
        .next()
        .map(|part| part[0])
        .or_else(|| first.get(1).copied());
    std::iter::once(first[0])
        .chain(second)
        .map(|unit| (unit as u8).to_ascii_uppercase() as char)
        .collect()
}

pub fn tone(seed: &[u16]) -> u32 {
    seed.iter().fold(0u32, |hash, &unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    }) % 3
}

pub fn methods(ids: &[Vec<u16>]) -> Vec<usize> {
    let mut seen = HashSet::new();
    ids.iter()
        .enumerate()
        .filter_map(|(i, id)| seen.insert(id).then_some(i))
        .collect()
}

#[derive(Deserialize)]
pub struct Reading {
    pub value: String,
    pub sub: Option<String>,
    pub hint: Option<String>,
}

#[derive(Deserialize)]
pub struct Overview {
    pub total: String,
    pub signups: Signups,
    pub sample: Option<String>,
    pub latest: Reading,
    pub approvals: Reading,
}

#[derive(Deserialize)]
pub struct Growth {
    pub total: String,
    pub week: String,
    pub month: String,
    pub sample: Option<String>,
    pub verification: Reading,
    pub mfa: Reading,
}

fn heading<T, E>(
    title: &str,
    subtitle: &str,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":title
        }),
        vec![],
    )?;
    let subtitle = draw(
        "p",
        json!({"className":"text-[13.5px] text-[color:var(--ink-muted)]","children":subtitle}),
        vec![],
    )?;
    draw(
        "header",
        json!({"className":"flex flex-col gap-1"}),
        vec![title, subtitle],
    )
}

struct Style {
    card: &'static str,
    number: &'static str,
    note: &'static str,
}

const OVERVIEW: Style = Style {
    card: "flex flex-col gap-2 px-[22px] py-5",
    number: "text-[32px]",
    note: "text-xs",
};
const GROWTH: Style = Style {
    card: "flex flex-col gap-[7px] px-[22px] py-[18px]",
    number: "text-[30px]",
    note: "text-[11.5px]",
};

pub(crate) const CARD: &str = "rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";
pub(crate) const PANEL_LABEL: &str =
    "text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
pub(crate) const PANELS: &str = "grid grid-cols-1 gap-4 sm:grid-cols-[1.35fr_1fr] sm:items-start";
const PAGE: &str = "flex flex-col gap-[22px]";

impl Style {
    fn card<T, E>(
        &self,
        label: &str,
        value: &str,
        sub: Option<&str>,
        hint: Option<&str>,
        draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut line =
            |class: &str, text: &str| draw("p", json!({"className":class,"children":text}), vec![]);
        let mut rows = vec![
            line(
                "text-[10.5px] font-bold uppercase tracking-[0.12em] text-[color:var(--ink-faint)]",
                label,
            )?,
            line(
                &format!(
                    "{} font-bold leading-none tracking-[-0.02em] text-[color:var(--ink)] tabular-nums",
                    self.number
                ),
                value,
            )?,
        ];
        if let Some(text) = sub.filter(|s| !s.is_empty()) {
            rows.push(line(
                "text-[12.5px] font-semibold text-[color:var(--ink-muted)]",
                text,
            )?);
        }
        if let Some(text) = hint.filter(|s| !s.is_empty()) {
            rows.push(line(
                &format!("{} text-[color:var(--ink-faint)]", self.note),
                text,
            )?);
        }
        draw(
            "div",
            json!({"className":format!("{CARD} {}",self.card)}),
            rows,
        )
    }
}

pub fn overview<T, E>(
    data: Overview,
    panels: T,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let header = heading(
        "Dashboard",
        "Overview of activity in your Super Admin account.",
        &mut draw,
    )?;
    let mut cards = vec![
        OVERVIEW.card("Total users", &data.total, None, None, &mut draw)?,
        OVERVIEW.card(
            &data.signups.label,
            &data.signups.value,
            None,
            data.sample.as_deref(),
            &mut draw,
        )?,
        OVERVIEW.card(
            "Latest signup",
            &data.latest.value,
            None,
            data.latest.hint.as_deref(),
            &mut draw,
        )?,
    ];
    let pending = OVERVIEW.card(
        "Businesses awaiting approval",
        &data.approvals.value,
        None,
        data.approvals.hint.as_deref(),
        &mut draw,
    )?;
    cards.push(draw(
        "Link",
        json!({"href":"/approvals","className":"group"}),
        vec![pending],
    )?);
    let summary = draw(
        "section",
        json!({"className":"grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4"}),
        cards,
    )?;
    draw(
        "div",
        json!({"className":PAGE}),
        vec![header, summary, panels],
    )
}

pub fn growth<T, E>(
    data: Growth,
    panels: T,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let header = heading(
        "Analytics",
        "User growth, sign-in methods, and security posture.",
        &mut draw,
    )?;
    let sample = data.sample.as_deref();
    let totals = vec![
        GROWTH.card("Total users", &data.total, None, None, &mut draw)?,
        GROWTH.card("New in last 7 days", &data.week, None, sample, &mut draw)?,
        GROWTH.card("New in last 30 days", &data.month, None, sample, &mut draw)?,
    ];
    let totals = draw(
        "section",
        json!({"className":"grid grid-cols-1 gap-4 sm:grid-cols-3"}),
        totals,
    )?;
    let rates = vec![
        GROWTH.card(
            "Email verification rate",
            &data.verification.value,
            data.verification.sub.as_deref(),
            sample,
            &mut draw,
        )?,
        GROWTH.card(
            "MFA adoption rate",
            &data.mfa.value,
            data.mfa.sub.as_deref(),
            data.mfa.hint.as_deref(),
            &mut draw,
        )?,
    ];
    let rates = draw(
        "section",
        json!({"className":"grid grid-cols-1 gap-4 sm:grid-cols-2"}),
        rates,
    )?;
    draw(
        "div",
        json!({"className":PAGE}),
        vec![header, totals, rates, panels],
    )
}

pub fn signup<T, E>(
    seed: &[u16],
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let (background, color) = match tone(seed) {
        0 => ("var(--avatar-green-bg)", "var(--avatar-green-ink)"),
        1 => ("var(--avatar-violet-bg)", "var(--avatar-violet-ink)"),
        _ => ("var(--avatar-amber-bg)", "var(--avatar-amber-ink)"),
    };
    let avatar = draw(
        "Avatar",
        json!({
            "aria-hidden":true,
            "className":"flex h-[30px] w-[30px] flex-none items-center justify-center rounded-full text-[10.5px] font-bold",
            "style":{"background":background,"color":color}
        }),
        vec![],
    )?;
    let link = draw(
        "Account",
        json!({"className":"truncate font-semibold text-[color:var(--ink)] hover:underline"}),
        vec![],
    )?;
    let identity = draw(
        "span",
        json!({"className":"flex min-w-0 items-center gap-2.5"}),
        vec![avatar, link],
    )?;
    let mut cells = vec![draw(
        "td",
        json!({"className":"px-[18px] py-3"}),
        vec![identity],
    )?];
    for field in ["Methods", "Joined"] {
        let value = draw(field, json!({}), vec![])?;
        cells.push(draw(
            "td",
            json!({"className":"px-[18px] py-3 text-[color:var(--ink-muted)]"}),
            vec![value],
        )?);
    }
    draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] last:border-b-0 hover:bg-[var(--screen-2)]"}),
        cells,
    )
}

fn signup_table<T, E>(
    rows: T,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut columns = Vec::with_capacity(3);
    for label in ["Email", "Login method", "Joined"] {
        columns.push(draw(
            "th",
            json!({"className":"px-[18px] py-2.5 font-bold","children":label}),
            vec![],
        )?);
    }
    let row = draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] text-left text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]"}),
        columns,
    )?;
    let head = draw("thead", json!({}), vec![row])?;
    let body = draw("tbody", json!({}), vec![rows])?;
    let table = draw(
        "table",
        json!({"className":"w-full min-w-[560px] border-collapse text-[13.5px]"}),
        vec![head, body],
    )?;
    draw("div", json!({"className":"overflow-x-auto"}), vec![table])
}

fn panel<T, E>(
    label: &str,
    href: &str,
    action: &str,
    body: T,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "h2",
        json!({"className":PANEL_LABEL,"children":label}),
        vec![],
    )?;
    let link = draw(
        "Link",
        json!({"href":href,"className":"text-[12.5px] font-semibold text-[color:var(--blue-text)] hover:underline","children":action}),
        vec![],
    )?;
    let header = draw(
        "div",
        json!({"className":"flex items-center justify-between border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-3"}),
        vec![title, link],
    )?;
    draw(
        "section",
        json!({"className":format!("{CARD} overflow-hidden")}),
        vec![header, body],
    )
}

pub fn recent<T, E>(
    rows: Option<T>,
    timeline: T,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let body = match rows {
        Some(entries) => signup_table(entries, &mut draw)?,
        None => draw(
            "div",
            json!({"className":"p-5 text-sm text-[color:var(--ink-faint)]","children":"No signups yet."}),
            vec![],
        )?,
    };
    let people = panel("Recent signups", "/users", "View all →", body, &mut draw)?;
    let activity = panel(
        "Recent admin activity",
        "/audit",
        "Audit log →",
        timeline,
        &mut draw,
    )?;
    draw("div", json!({"className":PANELS}), vec![people, activity])
}
