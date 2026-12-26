const MOBILE: &[&str] = &["passwordless", "thirdparty"];
const BUSINESS: &[&str] = &["emailpassword"];
pub const EXPORT_TENANT: &str = "public";

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPage {
    pub tenant_id: &'static str,
    pub limit: usize,
}

pub fn export_page(completed: usize, has_cursor: bool) -> Result<Option<ExportPage>, &'static str> {
    if completed != 0 && !has_cursor {
        return Ok(None);
    }
    if completed >= 200 {
        return Err("User export exceeded its pagination safety limit");
    }
    Ok(Some(ExportPage {
        tenant_id: EXPORT_TENANT,
        limit: 250,
    }))
}

pub fn parse_filter(value: &str) -> &str {
    match value {
        "mobile" | "business" => value,
        _ => "all",
    }
}

pub fn methods(filter: &str) -> Option<&'static [&'static str]> {
    match filter {
        "mobile" => Some(MOBILE),
        "business" => Some(BUSINESS),
        _ => None,
    }
}

pub fn is_mobile(methods: &[String]) -> bool {
    methods.iter().any(|id| MOBILE.contains(&id.as_str()))
}
