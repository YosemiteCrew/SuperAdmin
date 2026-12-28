use serde::Serialize;

#[derive(Serialize)]
pub struct Question {
    #[serde(rename = "type")]
    kind: &'static str,
    instructions: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    criteria: Option<[&'static str; 4]>,
}

#[derive(Serialize)]
pub struct Inquiry {
    id: &'static str,
    question: Question,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    model: &'static str,
    timeout_ms: u32,
    cache_seconds: u32,
    website_limit: usize,
    pass: f64,
    warn: f64,
    levels: [&'static str; 4],
    website: Inquiry,
    detail: Inquiry,
}

pub const EVALUATION: Evaluation = Evaluation {
    model: "jev-latest",
    timeout_ms: 1_500,
    cache_seconds: 300,
    website_limit: 4_000,
    pass: 0.8,
    warn: 0.4,
    levels: ["placeholder", "thin", "consistent", "strongly-consistent"],
    website: Inquiry {
        id: "is_official_site",
        question: Question {
            kind: "noul",
            instructions: "Is this web page the official site of the business named `businessName`?",
            criteria: None,
        },
    },
    detail: Inquiry {
        id: "detail_plausibility",
        question: Question {
            kind: "score",
            instructions: concat!(
                "The state is the identity block a business submitted when registering as an animal ",
                "care provider. Do these details read as a real, operating animal care business, or ",
                "as placeholder or filler text? Judge the content of the values, not whether the ",
                "fields are filled in.",
            ),
            criteria: Some([
                concat!(
                    "Placeholder. One or more values are filler rather than real: a specimen or example ",
                    "name, a test or demo value, a repeated or sequential identifier, a stand-in such as ",
                    "\"N/A\" or \"test\", or a certificate number that reads as invented for a form.",
                ),
                concat!(
                    "Thin. The values are not obviously fake but carry almost nothing specific: a generic ",
                    "trading name, a locality that does not narrow anything down, or so few filled fields ",
                    "that no particular business is identified.",
                ),
                concat!(
                    "Consistent. The values read as a real animal care business: a trading name that ",
                    "suits the business type, a real city and country, and identifiers in a shape an ",
                    "issuing authority would use.",
                ),
                concat!(
                    "Strongly consistent. The values corroborate one another and identify a specific ",
                    "operating animal care business: the name, business type, locality and certificate ",
                    "numbers all fit together as one real practice.",
                ),
            ]),
        },
    },
};

pub fn website_probability(value: Option<f64>) -> Option<f64> {
    value.filter(|p| (0.0..=1.0).contains(p))
}

pub fn probability_status<E>(
    probability: Option<f64>,
    pass: Option<f64>,
    warn: Option<f64>,
    mut compare: impl FnMut(usize) -> Result<bool, E>,
) -> Result<&'static str, E> {
    for (index, (threshold, status)) in [(pass, "pass"), (warn, "warn")].into_iter().enumerate() {
        let meets = match (probability, threshold) {
            (Some(p), Some(t)) => p >= t,
            _ => compare(index)?,
        };
        if meets {
            return Ok(status);
        }
    }
    Ok("fail")
}

pub fn status_detail(status: &str) -> Option<&'static str> {
    match status {
        "pass" => Some("Live, and the page appears to be the business's own site."),
        "warn" => Some("Live, but it is unclear if this is the business's official site."),
        "fail" => Some("Live, but it does not look like this business's site."),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Organization,
    Address,
}

pub fn plausibility_state<T, E>(
    name: T,
    mut read: impl FnMut(Source, &'static str) -> Result<Option<T>, E>,
) -> Result<[(&'static str, Option<T>); 9], E> {
    use Source::*;
    let mut field = |source, key| Ok((key, read(source, key)?));
    Ok([
        ("name", Some(name)),
        field(Organization, "type")?,
        field(Organization, "subType")?,
        field(Organization, "website")?,
        field(Address, "city")?,
        field(Address, "country")?,
        field(Organization, "healthAndSafetyCertNo")?,
        field(Organization, "animalWelfareComplianceCertNo")?,
        field(Organization, "fireAndEmergencyCertNo")?,
    ])
}

pub fn parse_answer<E>(
    score: Option<f64>,
    levels: u32,
    probability: impl FnOnce(u32) -> Result<Option<f64>, E>,
) -> Result<Option<(u32, f64)>, E> {
    let Some(score) = score.filter(|s| (-0.5..f64::from(levels) - 0.5).contains(s)) else {
        return Ok(None);
    };
    let index = score.round() as u32;
    let value = probability(index)?.filter(|p| p.is_finite()).unwrap_or(0.0);
    Ok(Some((index, value)))
}
