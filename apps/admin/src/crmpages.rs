use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub label: &'static str,
    pub connected: bool,
    pub connected_label: &'static str,
}

#[derive(Serialize)]
pub struct Link {
    pub href: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub plunk: Connection,
    pub discord: Connection,
    pub discord_fallback: &'static str,
    pub compose: Link,
    pub configure: Link,
}

pub fn overview(plunk: bool, discord: bool) -> Overview {
    Overview {
        plunk: Connection {
            label: "Plunk",
            connected: plunk,
            connected_label: "Configured",
        },
        discord: Connection {
            label: "Discord",
            connected: discord,
            connected_label: "Connected",
        },
        discord_fallback: if discord {
            "Webhook active"
        } else {
            "No webhook configured"
        },
        compose: Link {
            href: "/crm/compose",
            title: "Send campaign",
            description: "Compose and send via Plunk",
        },
        configure: Link {
            href: "/crm/discord",
            title: "Discord",
            description: "Configure webhook and broadcast",
        },
    }
}

pub fn show_failures(count: f64) -> bool {
    count > 0.0
}

#[derive(Serialize)]
pub struct Tab<'a> {
    pub key: &'a str,
    pub href: String,
    pub active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue<'a> {
    pub status: Option<&'a str>,
    pub next_prefix: String,
    pub tabs: Vec<Tab<'a>>,
}

pub fn queue<'a>(statuses: &'a [String], input: Option<&str>) -> Queue<'a> {
    let keys: Vec<_> = statuses
        .iter()
        .map(String::as_str)
        .filter(|&key| key != "spam")
        .chain(["all", "spam"])
        .collect();
    let selected = keys
        .iter()
        .copied()
        .find(|&key| Some(key) == input)
        .unwrap_or("new");
    let status = (selected != "all").then_some(selected);
    let query = status
        .map(|key| format!("status={key}&"))
        .unwrap_or_default();
    let tabs = keys
        .into_iter()
        .map(|key| Tab {
            key,
            active: key == selected,
            href: if key == "new" {
                "/crm/requests".into()
            } else {
                format!("/crm/requests?status={key}")
            },
        })
        .collect();
    Queue {
        status,
        next_prefix: format!("/crm/requests?{query}cursor="),
        tabs,
    }
}

/// Positions are UTF-16 offsets. A single word takes the original prefix,
/// including any leading separators.
pub fn initials(mask: &str) -> Vec<usize> {
    let mut start = true;
    let mut offsets = Vec::new();
    for (i, unit) in mask.encode_utf16().enumerate() {
        if unit != u16::from(b'x') {
            start = true;
        } else if start {
            offsets.push(i);
            if offsets.len() == 2 {
                return offsets;
            }
            start = false;
        }
    }
    (0..mask.encode_utf16().take(2).count()).collect()
}

pub fn avatar(points: &[u32], colors: u32) -> u32 {
    let hash = points
        .iter()
        .fold(0_u64, |sum, &point| (sum + u64::from(point)) % 255);
    hash as u32 % colors.max(1)
}

pub fn empty_message(list: &str, size: f64) -> Option<&'static str> {
    match (list, size) {
        ("campaigns", 0.0) => Some("No campaigns sent yet."),
        ("requests", 0.0) => Some("No contact requests here yet."),
        _ => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub color: u32,
    pub account_prefix: &'static str,
    pub prospect: &'static str,
    pub subscribed: &'static str,
    pub unsubscribed: &'static str,
}

pub fn card(points: &[u32], colors: u32) -> Card {
    Card {
        color: avatar(points, colors),
        account_prefix: "/users/",
        prospect: "Prospect (no account yet)",
        subscribed: "Newsletter opt-in",
        unsubscribed: "No newsletter consent",
    }
}
