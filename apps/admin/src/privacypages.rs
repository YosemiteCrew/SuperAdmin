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

#[derive(Debug, PartialEq)]
pub struct Deadline {
    pub days: f64,
    pub tone: &'static str,
}

pub fn deadline<E>(
    status: Option<&str>,
    now: f64,
    mut due_at: impl FnMut() -> Result<f64, E>,
) -> Result<Option<Deadline>, E> {
    if !matches!(status, Some("received" | "in_progress")) {
        return Ok(None);
    }
    let distance = (due_at()? - now) / 86_400_000.0;
    let days = distance.abs().ceil().copysign(distance);
    let deadline = if due_at()? < now {
        Deadline {
            days: days.abs(),
            tone: "overdue",
        }
    } else {
        Deadline {
            days,
            tone: if days <= 7.0 { "soon" } else { "later" },
        }
    };
    Ok(Some(deadline))
}
