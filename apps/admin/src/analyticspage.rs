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
