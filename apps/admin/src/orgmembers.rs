//! Presentation choices for organization membership and avatars.
use serde::Serialize;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Members {
    Unavailable {
        message: &'static str,
    },
    Empty {
        message: &'static str,
        notice: &'static str,
    },
    List {
        separator: char,
        since: &'static str,
    },
}

pub fn members(available: bool, length: f64, count: f64) -> Members {
    if !available {
        Members::Unavailable {
            message: "Couldn't load the member list. The rest of this page is unaffected.",
        }
    } else if length == 0.0 {
        Members::Empty {
            message: "No active members.",
            notice: if count > 0.0 {
                " The count above disagrees, which means some memberships were not matched — worth reporting."
            } else {
                ""
            },
        }
    } else {
        Members::List {
            separator: '\0',
            since: "Member since ",
        }
    }
}

pub fn use_role_code(is_null: bool, is_undefined: bool) -> bool {
    is_null || is_undefined
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinDate {
    Locale(&'static str),
    Fallback(&'static str),
}

pub fn join_date(invalid: bool) -> JoinDate {
    if invalid {
        JoinDate::Fallback("—")
    } else {
        JoinDate::Locale("en-US")
    }
}

pub fn avatar_dimension(size: f64, icon: bool) -> u8 {
    match (size >= 44.0, icon) {
        (true, true) => 21,
        (true, false) => 14,
        (false, true) => 17,
        (false, false) => 11,
    }
}
