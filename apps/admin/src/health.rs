#[derive(Debug, PartialEq)]
pub struct PublicHealth {
    pub status: &'static str,
    pub database: &'static str,
    pub http_status: u16,
    pub contact: &'static str,
    pub consent: &'static str,
    pub uptime: f64,
}

fn intake(configured: bool) -> &'static str {
    if configured {
        "configured"
    } else {
        "unconfigured"
    }
}

pub fn public_health(up: bool, contact: bool, consent: bool, start: f64, now: f64) -> PublicHealth {
    let (status, database, http_status) = if up {
        ("ok", "up", 200)
    } else {
        ("degraded", "down", 503)
    };
    PublicHealth {
        status,
        database,
        http_status,
        contact: intake(contact),
        consent: intake(consent),
        uptime: ((now - start) / 1000.0).floor(),
    }
}

pub const CACHE_CONTROL: &str = "no-store, max-age=0";

pub fn build_info<'a>(
    env: Option<&'a str>,
    revision: Option<&'a str>,
) -> (&'a str, Option<&'a str>) {
    (
        env.unwrap_or("development"),
        revision.map(crate::trim).filter(|s| !s.is_empty()),
    )
}

pub fn service_check(ok: bool, start: f64, now: f64) -> (&'static str, f64) {
    (if ok { "ok" } else { "error" }, now - start)
}

fn megabytes(bytes: f64) -> f64 {
    let mb = bytes / 1_048_576.0;
    if mb.fract() == -0.5 {
        mb.ceil()
    } else {
        mb.round()
    }
}

pub fn runtime_stats(rss: f64, used: f64, total: f64, uptime: f64) -> ([f64; 3], f64) {
    ([rss, used, total].map(megabytes), uptime.floor())
}

pub fn format_uptime<E>(
    seconds: f64,
    mut number: impl FnMut(f64) -> Result<String, E>,
) -> Result<String, E> {
    let days = (seconds / 86400.0).floor();
    let hours = ((seconds % 86400.0) / 3600.0).floor();
    let minutes = ((seconds % 3600.0) / 60.0).floor();
    if days > 0.0 {
        Ok(format!(
            "{}d {}h {}m",
            number(days)?,
            number(hours)?,
            number(minutes)?
        ))
    } else if hours > 0.0 {
        Ok(format!("{}h {}m", number(hours)?, number(minutes)?))
    } else {
        Ok(format!(
            "{}m {}s",
            number(minutes)?,
            number(seconds % 60.0)?
        ))
    }
}
