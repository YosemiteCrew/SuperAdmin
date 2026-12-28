use crate::dashboard::{CARD, PANEL_LABEL, PANELS};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const LIMIT: usize = 500;
pub const DAYS: usize = 14;
const DAY: f64 = 86_400_000.0;

pub fn sample_hint(size: usize) -> Option<String> {
    (size == LIMIT).then(|| format!("Based on the {LIMIT} newest users"))
}

pub fn recent(times: &[f64], now: f64, days: u32) -> usize {
    let cutoff = now - f64::from(days) * DAY;
    times.iter().filter(|&&time| time >= cutoff).count()
}

pub fn percentage(count: usize, total: usize) -> Option<String> {
    (total > 0).then(|| format!("{}%", (count as f64 / total as f64 * 100.0).round()))
}

pub fn verification(verified: usize, accounts: usize) -> (String, Option<String>) {
    match percentage(verified, accounts) {
        Some(rate) => (
            rate,
            Some(format!("{verified} of {accounts} email accounts")),
        ),
        None => ("N/A".into(), None),
    }
}

#[derive(Default)]
pub struct Methods {
    indices: BTreeMap<Vec<u16>, usize>,
    rows: Vec<(usize, usize)>,
}

impl Methods {
    /// Keep the first occurrence for display, even when counts tie.
    pub fn add(&mut self, recipes: impl IntoIterator<Item = (usize, Vec<u16>)>) {
        let mut seen = BTreeSet::new();
        for (index, recipe) in recipes {
            let row = *self.indices.entry(recipe).or_insert_with(|| {
                self.rows.push((index, 0));
                self.rows.len() - 1
            });
            if seen.insert(row) {
                self.rows[row].1 += 1;
            }
        }
    }

    pub fn ranked(mut self) -> Vec<(usize, usize)> {
        self.rows
            .sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        self.rows
    }
}

pub fn trend(times: &[f64], midnight: f64) -> [(f64, usize); DAYS] {
    std::array::from_fn(|index| {
        let start = midnight - (DAYS - 1 - index) as f64 * DAY;
        let count = times
            .iter()
            .filter(|&&time| time >= start && time < start + DAY)
            .count();
        (start, count)
    })
}

pub fn peak(days: &[(f64, usize)]) -> Option<usize> {
    let max = days.iter().map(|day| day.1).max()?.max(1);
    days.iter().position(|day| day.1 == max)
}

pub fn width(count: usize, max: usize) -> f64 {
    count as f64 / max.max(1) as f64 * 100.0
}

#[derive(Deserialize)]
pub struct Day {
    label: String,
    count: usize,
    width: String,
}

#[derive(Deserialize)]
pub struct Peak {
    label: String,
    count: usize,
    suffix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    trend: Vec<Day>,
    peak_day: Option<Peak>,
    sample: Option<String>,
}

fn bar<T, E>(
    day: &Day,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let label = draw(
        "span",
        json!({"className":"w-[46px] shrink-0 text-[11px] text-[color:var(--ink-faint)] tabular-nums","children":day.label}),
        vec![],
    )?;
    let fill = draw(
        "span",
        json!({"className":"block h-full rounded-full bg-[var(--blue)]","style":{"width":day.width}}),
        vec![],
    )?;
    let track = draw(
        "span",
        json!({"className":"h-[9px] flex-1 overflow-hidden rounded-full bg-[var(--inset)]"}),
        vec![fill],
    )?;
    let count = draw(
        "span",
        json!({"className":"w-[26px] shrink-0 text-right text-[11.5px] font-semibold text-[color:var(--ink)] tabular-nums","children":day.count}),
        vec![],
    )?;
    draw(
        "li",
        json!({"key":day.label,"className":"flex items-center gap-3"}),
        vec![label, track, count],
    )
}

fn chart<T, E>(
    data: &Chart,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut labels = vec![draw(
        "h2",
        json!({"className":PANEL_LABEL,"children":["Signups · last ",data.trend.len()," days"]}),
        vec![],
    )?];
    if let Some(hint) = data.sample.as_deref().filter(|s| !s.is_empty()) {
        labels.push(draw(
            "span",
            json!({"className":"text-[11.5px] text-[color:var(--ink-faint)]","children":hint}),
            vec![],
        )?);
    }
    let heading = draw(
        "div",
        json!({"className":"flex items-center justify-between"}),
        labels,
    )?;
    let bars = data
        .trend
        .iter()
        .map(|day| bar(day, draw))
        .collect::<Result<_, _>>()?;
    let list = draw("ul", json!({"className":"mt-3 flex flex-col gap-1"}), bars)?;
    draw(
        "section",
        json!({"className":format!("{CARD} px-[22px] py-5")}),
        vec![heading, list],
    )
}

pub fn method_row<T, E>(
    id: &str,
    count: usize,
    share: &str,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let icon = match id {
        "emailpassword" => "Mail",
        "thirdparty" => "Google",
        "passwordless" => "Phone",
        _ => "Key",
    };
    let glyph = draw(icon, json!({}), vec![])?;
    let badge = draw(
        "span",
        json!({"aria-hidden":true,"className":"flex h-[30px] w-[30px] flex-none items-center justify-center rounded-[10px] bg-[var(--nav-active-bg)] text-[15px] text-[color:var(--nav-active)]"}),
        vec![glyph],
    )?;
    let name = draw("Method", json!({}), vec![])?;
    let identity = draw(
        "span",
        json!({"className":"flex items-center gap-2.5"}),
        vec![badge, name],
    )?;
    let method = draw(
        "td",
        json!({"className":"px-[18px] py-3.5 font-semibold text-[color:var(--ink)]"}),
        vec![identity],
    )?;
    let value = draw(
        "td",
        json!({"className":"px-[18px] py-3.5 text-right font-bold text-[color:var(--ink)] tabular-nums","children":count}),
        vec![],
    )?;
    let ratio = draw(
        "td",
        json!({"className":"w-[52px] px-[18px] py-3.5 text-right text-[11.5px] text-[color:var(--ink-faint)] tabular-nums","children":share}),
        vec![],
    )?;
    draw(
        "tr",
        json!({"className":"border-b border-[var(--hairline)] last:border-b-0"}),
        vec![method, value, ratio],
    )
}

fn method_panel<T, E>(
    rows: Option<T>,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = draw(
        "h2",
        json!({"className":PANEL_LABEL,"children":"Sign-in methods"}),
        vec![],
    )?;
    let header = draw(
        "div",
        json!({"className":"border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-3"}),
        vec![title],
    )?;
    let content = if let Some(entries) = rows {
        let body = draw("tbody", json!({}), vec![entries])?;
        let table = draw(
            "table",
            json!({"className":"min-w-[360px] border-collapse text-[13.5px]"}),
            vec![body],
        )?;
        draw("div", json!({"className":"overflow-x-auto"}), vec![table])?
    } else {
        draw(
            "div",
            json!({"className":"p-5 text-sm text-[color:var(--ink-faint)]","children":"No users yet."}),
            vec![],
        )?
    };
    draw(
        "section",
        json!({"className":format!("{CARD} overflow-hidden")}),
        vec![header, content],
    )
}

fn peak_note<T, E>(
    day: Peak,
    days: usize,
    draw: &mut impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let star = draw(
        "Sparkles",
        json!({"aria-hidden":true,"className":"text-[13px]"}),
        vec![],
    )?;
    let title = draw("Text", json!("Peak day"), vec![])?;
    let header = draw(
        "h2",
        json!({"className":"flex items-center gap-2 text-[10.5px] font-bold uppercase tracking-[0.12em] text-[color:var(--ink-faint)]"}),
        vec![star, title],
    )?;
    let signups = draw(
        "em",
        json!({"className":"italic text-[color:var(--blue-text)]","children":[day.count," signup",day.suffix]}),
        vec![],
    )?;
    let line = vec![
        draw("Text", json!(day.label), vec![])?,
        draw("Text", json!(":"), vec![])?,
        draw("Text", json!(" "), vec![])?,
        signups,
        draw("Text", json!(", the busiest of the last "), vec![])?,
        draw("Text", json!(days), vec![])?,
        draw("Text", json!(" days."), vec![])?,
    ];
    let detail = draw(
        "p",
        json!({"className":"font-[family-name:var(--font-serif-display)] text-[21px] font-normal leading-[1.3] tracking-[-0.01em] text-[color:var(--ink)]"}),
        line,
    )?;
    draw(
        "section",
        json!({"className":"flex flex-col gap-2 rounded-[18px] border border-[var(--hairline)] bg-[var(--screen-2)] px-5 py-[18px]"}),
        vec![header, detail],
    )
}

pub fn panels<T, E>(
    data: Chart,
    rows: Option<T>,
    mut draw: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let history = chart(&data, &mut draw)?;
    let mut side = vec![method_panel(rows, &mut draw)?];
    if let Some(peak) = data.peak_day {
        side.push(peak_note(peak, data.trend.len(), &mut draw)?);
    }
    let side = draw("div", json!({"className":"flex flex-col gap-4"}), side)?;
    draw("div", json!({"className":PANELS}), vec![history, side])
}
