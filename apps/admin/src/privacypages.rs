pub const STATS: [(&str, &str); 3] = [("total", "Total"), ("open", "Open"), ("overdue", "Overdue")];

pub fn tone(key: &str, overdue: f64) -> Option<&'static str> {
    match key {
        "open" => Some("blue"),
        "overdue" if overdue > 0.0 => Some("danger"),
        "overdue" => Some("neutral"),
        _ => None,
    }
}

pub fn can_erase(kind: Option<&str>) -> bool {
    kind == Some("erasure")
}

pub fn empty_section(section: &str, is_null: bool, count: Option<f64>) -> Option<&'static str> {
    match section {
        "lead" if is_null => Some("this address is not a marketing lead"),
        "consent" if count == Some(0.0) => Some("no consent decisions are linked to this address"),
        _ => None,
    }
}

pub fn newsletter(subscribed: bool) -> &'static str {
    if subscribed {
        "Subscribed"
    } else {
        "Not subscribed"
    }
}

pub fn consent(granted: bool) -> (&'static str, &'static str) {
    if granted {
        ("granted", "text-[color:var(--avatar-green-ink)]")
    } else {
        ("withdrawn", "text-[color:var(--danger-text)]")
    }
}
