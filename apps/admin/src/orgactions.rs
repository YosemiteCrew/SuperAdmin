use serde::Serialize;

pub const DETAIL: &str = "/organizations/";
pub const TARGET: &str = "organization";
pub const NOTE: &str = "org.note_add";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPlan {
    pub patch: Option<serde_json::Value>,
    pub action: &'static str,
    pub target_type: &'static str,
    pub include_environment: bool,
    pub views: [&'static str; 4],
}

pub fn status<E>(
    intent: &str,
    environment: &str,
    default_environment: &str,
    read: impl FnOnce(&str) -> Result<Option<bool>, E>,
) -> Result<Option<StatusPlan>, E> {
    let (field, value, action) = match intent {
        "verify" => ("isVerified", true, "org.verify"),
        "suspend" => ("isActive", false, "org.suspend"),
        "reactivate" => ("isActive", true, "org.reactivate"),
        _ => return Ok(None),
    };
    let current = read(field)?;
    Ok(Some(StatusPlan {
        patch: (current != Some(value)).then(|| serde_json::json!({ (field): value })),
        action,
        target_type: TARGET,
        include_environment: environment != default_environment,
        views: ["/organizations", DETAIL, "/approvals", "/dashboard"],
    }))
}

fn blank(value: &[u16]) -> bool {
    value
        .iter()
        .all(|&unit| char::from_u32(unit.into()).is_some_and(crate::js_space))
}

pub fn validate_note(org: &[u16], content: &[u16], max: usize) -> Result<(), String> {
    if blank(org) {
        return Err("Missing org".into());
    }
    if blank(content) {
        return Err("Note is empty".into());
    }
    if content.len() > max {
        return Err(format!("Note too long (max {max} characters)"));
    }
    Ok(())
}
