use crate::{js_space, text, trim};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    email: usize,
    name: usize,
    company: usize,
    phone: usize,
    subject: usize,
    message: usize,
    source_url: usize,
    source_request_id: usize,
}

pub const LIMITS: Limits = Limits {
    email: 254,
    name: 200,
    company: 200,
    phone: 50,
    subject: 300,
    message: 5000,
    source_url: 500,
    source_request_id: 100,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact<'a> {
    email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    company: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phone: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<&'a str>,
    message: &'a str,
    newsletter_consent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_request_id: Option<&'a str>,
}

fn address(raw: &str) -> Option<String> {
    let value = trim(raw).to_lowercase();
    let (local, domain) = value.split_once('@')?;
    let (name, suffix) = domain.rsplit_once('.')?;
    if local.is_empty()
        || name.is_empty()
        || suffix.is_empty()
        || domain.contains('@')
        || value.chars().any(js_space)
        || value.encode_utf16().count() > LIMITS.email
    {
        return None;
    }
    Some(value)
}

fn subject(kind: Option<&str>) -> Option<&'static str> {
    match kind? {
        "GENERAL_ENQUIRY" => Some("General Enquiry"),
        "FEATURE_REQUEST" => Some("Feature Request"),
        "DSAR" => Some("Data Subject Access Request"),
        "COMPLAINT" => Some("Complaint"),
        _ => None,
    }
}

pub fn parse(input: &Value) -> Option<Contact<'_>> {
    let field = |key: &str, max| text(input.get(key).and_then(Value::as_str), max);
    let source_request_id = match input.get("sourceRequestId") {
        None | Some(Value::Null) => None,
        Some(value) => Some(text(value.as_str(), LIMITS.source_request_id)?),
    };
    Some(Contact {
        email: address(input.get("email")?.as_str()?)?,
        name: field("name", LIMITS.name).or_else(|| field("fullName", LIMITS.name)),
        company: field("company", LIMITS.company),
        phone: field("phone", LIMITS.phone),
        subject: field("subject", LIMITS.subject).or_else(|| subject(input.get("type")?.as_str())),
        message: field("message", LIMITS.message)?,
        newsletter_consent: input.get("newsletterConsent").and_then(Value::as_bool) == Some(true),
        source_url: field("sourceUrl", LIMITS.source_url),
        source_request_id,
    })
}

pub fn filled_website(value: Option<&str>) -> bool {
    value.is_some_and(|field| !trim(field).is_empty())
}
