use serde::Serialize;
use serde_json::Value;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Web,
    Mobile,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Analytics,
    Marketing,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Decision {
    pub category: Category,
    pub granted: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission<'a> {
    pub consent_id: &'a str,
    pub source: Source,
    pub decisions: Vec<Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy_version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<&'a str>,
}

fn text(input: Option<&str>, max: usize) -> Option<&str> {
    let value = crate::trim(input?);
    (!value.is_empty() && value.encode_utf16().count() <= max).then_some(value)
}

pub const MAX_DECISIONS: usize = 8;

fn decisions(input: &Value) -> Option<Vec<Decision>> {
    let items = input.as_array()?;
    if !(1..=MAX_DECISIONS).contains(&items.len()) {
        return None;
    }
    let mut result: Vec<Decision> = Vec::new();
    for item in items {
        let category = match item.get("category")?.as_str()? {
            "analytics" => Category::Analytics,
            "marketing" => Category::Marketing,
            _ => return None,
        };
        let granted = item.get("granted")?.as_bool()?;
        if let Some(previous) = result.iter_mut().find(|d| d.category == category) {
            previous.granted = granted;
        } else {
            result.push(Decision { category, granted });
        }
    }
    Some(result)
}

pub fn parse<'a>(input: &'a Value, agent: Option<&'a str>) -> Option<Submission<'a>> {
    let field = |key: &str, max| text(input.get(key).and_then(Value::as_str), max);
    let consent_id = field("consentId", 200)?;
    let source = match input.get("source")?.as_str()? {
        "web" => Source::Web,
        "mobile" => Source::Mobile,
        _ => return None,
    };
    let email = field("email", 254).map(str::to_lowercase);
    let user_id = field("userId", 200);
    if [Some(consent_id), email.as_deref(), user_id]
        .into_iter()
        .flatten()
        .any(|v| v == "[erased]" || v.starts_with("[erased]:"))
    {
        return None;
    }
    Some(Submission {
        consent_id,
        source,
        decisions: decisions(input.get("decisions")?)?,
        email,
        user_id,
        policy_version: field("policyVersion", 50),
        user_agent: text(agent, 500),
    })
}
