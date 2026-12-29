use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub status: &'static str,
    pub detail: &'static str,
}

pub fn has_address<E>(mut present: impl FnMut(&str) -> Result<bool, E>) -> Result<bool, E> {
    Ok((present("addressLine")? || present("city")?) && present("country")?)
}

pub fn structural_checks<E>(
    mut present: impl FnMut(&str) -> Result<bool, E>,
) -> Result<[Check; 5], E> {
    let cert = present("healthAndSafetyCertNo")?
        || present("animalWelfareComplianceCertNo")?
        || present("fireAndEmergencyCertNo")?;
    let row = |id, label, passed: bool, detail| Check {
        id,
        label,
        status: if passed { "pass" } else { "warn" },
        detail,
    };
    Ok([
        row(
            "phone",
            "Phone",
            present("phoneNo")?,
            if present("phoneNo")? {
                "Contact number on file."
            } else {
                "No phone number."
            },
        ),
        row(
            "address",
            "Address",
            present("address")?,
            if present("address")? {
                "Postal address on file."
            } else {
                "Address incomplete."
            },
        ),
        row(
            "taxId",
            "Tax ID",
            present("taxId")?,
            if present("taxId")? {
                "Tax ID provided."
            } else {
                "No tax ID."
            },
        ),
        row(
            "certs",
            "Compliance certs",
            cert,
            if cert {
                "At least one compliance certificate."
            } else {
                "No compliance certificates."
            },
        ),
        row(
            "places",
            "Google Places",
            present("googlePlacesId")?,
            if present("googlePlacesId")? {
                "Linked to a Google Places listing."
            } else {
                "Not linked to Google Places."
            },
        ),
    ])
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub status: &'static str,
    pub detail: &'static str,
}

pub fn plausibility_details() -> std::collections::BTreeMap<&'static str, Verdict> {
    let verdict = |status, detail| Verdict { status, detail };
    std::collections::BTreeMap::from([
        (
            "placeholder",
            verdict("fail", "The submitted details read as placeholder text."),
        ),
        (
            "thin",
            verdict(
                "warn",
                "The submitted details are thin for an operating business.",
            ),
        ),
        (
            "consistent",
            verdict("pass", "The submitted details read as a real business."),
        ),
        (
            "strongly-consistent",
            verdict("pass", "The submitted details corroborate one another."),
        ),
    ])
}

#[derive(Deserialize)]
pub struct Signal {
    pub id: String,
    pub status: Option<String>,
}

pub fn aggregate(checks: &[Signal]) -> &'static str {
    let status = |id: &str| {
        checks
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.status.as_deref())
    };
    if status("plausibility") == Some("fail") {
        return "unverified";
    }
    let passes = checks
        .iter()
        .filter(|c| {
            !matches!(c.id.as_str(), "website" | "plausibility")
                && c.status.as_deref() == Some("pass")
        })
        .count();
    match (status("website") == Some("pass"), passes >= 3) {
        (true, true) => "corroborated",
        (false, false) => "unverified",
        _ => "partial",
    }
}
