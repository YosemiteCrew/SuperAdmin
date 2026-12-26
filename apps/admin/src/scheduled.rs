#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Provider {
    Instagram,
    TikTok,
}

pub const ACTOR: &str = "scheduler:social-poster";

#[derive(Debug, PartialEq)]
pub enum Rejection {
    Disabled,
    Unauthorized,
    Unconfigured(Provider),
    Multipart,
}

impl Rejection {
    pub fn response(&self) -> (u16, &'static str) {
        match self {
            Self::Disabled => (503, "Scheduled posting is not enabled"),
            Self::Unauthorized => (401, "Unauthorized"),
            Self::Unconfigured(Provider::Instagram) => (503, "Instagram posting is not configured"),
            Self::Unconfigured(Provider::TikTok) => (503, "TikTok posting is not configured"),
            Self::Multipart => (400, "Expected a multipart form body"),
        }
    }
}

impl Provider {
    pub fn upload_fields(self) -> &'static [&'static str] {
        match self {
            Self::Instagram => &["options"],
            Self::TikTok => &["mode", "options"],
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Check {
    Verify(&'static str),
    Configure,
}

pub fn prepare<E>(
    provider: Provider,
    enabled: bool,
    mut check: impl FnMut(Check) -> Result<bool, E>,
) -> Result<Option<Rejection>, E> {
    if !enabled {
        return Ok(Some(Rejection::Disabled));
    }
    if !check(Check::Verify("x-scheduler-key"))? {
        return Ok(Some(Rejection::Unauthorized));
    }
    if !check(Check::Configure)? {
        return Ok(Some(Rejection::Unconfigured(provider)));
    }
    Ok(None)
}
