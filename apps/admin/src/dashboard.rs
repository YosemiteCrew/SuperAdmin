use serde::Serialize;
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

#[derive(Serialize)]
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
