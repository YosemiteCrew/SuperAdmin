//! Destination policy for parsed webhook URLs.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Destination {
    https: bool,
    host: Host,
    has_port: bool,
    has_userinfo: bool,
    has_query: bool,
    has_fragment: bool,
    prefix: bool,
    first: Segment,
    second: Segment,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Host {
    Discord,
    Legacy,
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Segment {
    Decimal,
    Word,
    Empty,
    Other,
}

impl Destination {
    fn allowed(&self) -> bool {
        self.https
            && matches!(self.host, Host::Discord | Host::Legacy)
            && !self.has_port
            && !self.has_userinfo
            && !self.has_query
            && !self.has_fragment
            && self.prefix
            && matches!(self.first, Segment::Decimal)
            && matches!(self.second, Segment::Decimal | Segment::Word)
    }
}

pub fn allowed(facts: serde_json::Value) -> bool {
    // Require named fields and plain tags, excluding alternate Serde representations.
    if !["host", "first", "second"]
        .iter()
        .all(|key| facts[*key].is_string())
    {
        return false;
    }
    serde_json::from_value::<Destination>(facts).is_ok_and(|destination| destination.allowed())
}
