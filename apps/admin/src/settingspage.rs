pub fn session_indices(present: &[bool]) -> Vec<usize> {
    present
        .iter()
        .enumerate()
        .filter_map(|(index, &available)| available.then_some(index))
        .collect()
}

pub fn device_label(verified: Option<usize>) -> String {
    match verified {
        None => "Status unavailable".into(),
        Some(0) => "No verified device".into(),
        Some(1) => "1 verified device".into(),
        Some(count) => format!("{count} verified devices"),
    }
}

pub fn admin_label(count: f64) -> &'static str {
    if count == 1.0 {
        "account holds"
    } else {
        "accounts hold"
    }
}

pub fn bootstrap_placeholder(count: f64) -> Option<&'static str> {
    if count > 0.0 {
        None
    } else {
        Some("None configured (set SUPERADMIN_BOOTSTRAP_EMAILS).")
    }
}
