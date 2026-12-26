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
