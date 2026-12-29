use crate::trim;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Business {
    pub name: String,
    pub is_active: bool,
    pub is_verified: bool,
}

impl Business {
    pub fn state(&self) -> &'static str {
        state(self.is_active, self.is_verified)
    }
}

pub fn state(active: bool, verified: bool) -> &'static str {
    match (active, verified) {
        (false, _) => "suspended",
        (true, true) => "verified",
        (true, false) => "pending",
    }
}

pub fn parse_filter(value: &str) -> &str {
    match value {
        "pending" | "verified" | "suspended" => value,
        _ => "all",
    }
}

/// Keep each UTF-16 code unit distinct, including an isolated half of a pair.
pub fn directory_key(folded: &[u16]) -> String {
    folded
        .iter()
        .map(|&unit| {
            let code = u32::from(unit);
            let scalar = if code < 0x80 {
                code
            } else {
                0xf0000 + code - 0x80
            };
            char::from_u32(scalar).expect("ASCII or a supplementary private-use character")
        })
        .collect()
}

pub fn matching(rows: &[Business], filter: &str, query: &str) -> Vec<usize> {
    let search = trim(query).to_lowercase();
    rows.iter()
        .enumerate()
        .filter(|(_, row)| filter == "all" || row.state() == filter)
        .filter(|(_, row)| search.is_empty() || row.name.to_lowercase().contains(&search))
        .map(|(index, _)| index)
        .collect()
}

#[derive(Default, Debug, PartialEq, Serialize)]
pub struct Counts {
    pub all: usize,
    pub pending: usize,
    pub verified: usize,
    pub suspended: usize,
}

pub fn counts(rows: &[Business]) -> Counts {
    let mut result = Counts {
        all: rows.len(),
        ..Counts::default()
    };
    for row in rows {
        match row.state() {
            "pending" => result.pending += 1,
            "verified" => result.verified += 1,
            _ => result.suspended += 1,
        }
    }
    result
}

pub fn oldest_first(created: &[Option<i64>]) -> Vec<usize> {
    let mut order: Vec<_> = (0..created.len()).collect();
    order.sort_by_key(|&index| created[index].unwrap_or(i64::MAX));
    order
}

pub fn approval_queue<T: Copy, E>(
    pending: &[T],
    mut created: impl FnMut(T) -> Result<f64, E>,
) -> Result<Vec<T>, E> {
    let mut dates = Vec::with_capacity(pending.len());
    for &entry in pending {
        let instant = created(entry)?;
        dates.push(instant.is_finite().then_some(instant as i64));
    }
    Ok(oldest_first(&dates)
        .into_iter()
        .map(|index| pending[index])
        .collect())
}

pub fn waiting_label(created: f64, now: f64) -> String {
    if created.is_nan() {
        return "Waiting".into();
    }
    let days = ((now - created) / 86_400_000.0).floor();
    if days <= 0.0 {
        "Waiting less than a day".into()
    } else if days == 1.0 {
        "Waiting 1 day".into()
    } else if days == f64::INFINITY {
        "Waiting Infinity days".into()
    } else {
        format!("Waiting {days} days")
    }
}
