use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Directory {
    pub search: bool,
    pub keep_type: bool,
    pub current: Vec<&'static str>,
    pub first: Option<Vec<&'static str>>,
    pub clear: Option<Vec<&'static str>>,
    pub next: Vec<&'static str>,
}

pub fn directory(search: bool, cursor: bool, filtered: bool) -> Directory {
    let fields = |with_search: bool, with_cursor: bool| {
        let mut keys = Vec::new();
        if with_search && search {
            keys.push("search");
        }
        if with_cursor {
            keys.push("cursor");
        }
        if filtered {
            keys.push("type");
        }
        keys
    };
    Directory {
        search,
        keep_type: filtered,
        current: fields(true, cursor),
        first: cursor.then(|| fields(true, false)),
        clear: search.then(|| fields(false, false)),
        next: fields(true, true),
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub truncate_at: Option<usize>,
    pub joined: bool,
    pub title: &'static str,
}

pub fn row(id_units: f64, signed_in: bool) -> Row {
    Row {
        truncate_at: (id_units > 14.0).then_some(14),
        joined: !signed_in,
        title: if signed_in {
            "Last sign-in"
        } else {
            "Has not signed in since lastSignInAt tracking was enabled — falling back to account creation time"
        },
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub bootstrap: bool,
    pub own: bool,
    pub admin: bool,
    pub verified_devices: usize,
    pub email_methods: usize,
    pub all_verified: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub access: &'static str,
    pub role_hint: &'static str,
    pub can_manage: bool,
    pub email_verified: Option<bool>,
    pub has_device: bool,
    pub totp_status_label: String,
}

pub fn detail(account: Account) -> Detail {
    let access = if account.bootstrap {
        "bootstrap"
    } else if account.admin {
        "role"
    } else {
        "none"
    };
    let role_hint = if account.bootstrap {
        "Granted via the environment bootstrap allowlist and cannot be changed from here."
    } else if account.own {
        "You cannot change your own access."
    } else if account.admin {
        "Can manage every user and organization in this panel."
    } else {
        "Standard account with no super-admin access."
    };
    Detail {
        access,
        role_hint,
        can_manage: !account.bootstrap && !account.own,
        email_verified: (account.email_methods > 0).then_some(account.all_verified),
        has_device: account.verified_devices > 0,
        totp_status_label: match account.verified_devices {
            0 => "No verified TOTP device".into(),
            1 => "TOTP active (1 device)".into(),
            n => format!("TOTP active ({n} devices)"),
        },
    }
}
