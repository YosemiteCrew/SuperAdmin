use crate::{js_space, trim};

pub fn valid_email(raw: &str) -> bool {
    let email = trim(raw);
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    let Some((host, suffix)) = domain.rsplit_once('.') else {
        return false;
    };
    !local.is_empty()
        && !host.is_empty()
        && !suffix.is_empty()
        && !domain.contains('@')
        && !email.chars().any(js_space)
        && email.encode_utf16().count() <= 254
}

pub const FIELDS: [&str; 3] = ["name", "company", "phone"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Upsert,
    Fill(usize),
    Backdate,
    ParallelFills,
    Lookup,
    FindOldest,
    Claim,
    Insert,
    Verify,
    Conflict,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored {
    Missing,
    Same,
    Different,
}

impl Step {
    pub fn next(self, sourced: bool, fills: [bool; 3], stored: Stored) -> Self {
        use Step::*;
        let fill = |start| (start..FIELDS.len()).find(|&i| fills[i]).map_or(Done, Fill);
        match self {
            Upsert if sourced => Backdate,
            Upsert => fill(0),
            Fill(i) => fill(i + 1),
            Backdate => ParallelFills,
            ParallelFills => Lookup,
            Lookup if stored == Stored::Missing => FindOldest,
            Lookup | Verify if stored == Stored::Same => Done,
            Lookup | Verify => Conflict,
            FindOldest if stored == Stored::Missing => Insert,
            FindOldest => Claim,
            Insert => Verify,
            Claim | Done => Done,
            Conflict => Conflict,
        }
    }
}
