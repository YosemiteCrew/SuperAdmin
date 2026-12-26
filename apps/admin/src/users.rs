const MOBILE: &[&str] = &["passwordless", "thirdparty"];
const BUSINESS: &[&str] = &["emailpassword"];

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
