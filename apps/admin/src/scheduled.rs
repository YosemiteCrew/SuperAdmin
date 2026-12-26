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
    CrossOrigin,
    InvalidJson,
    MissingContainer,
    MissingPublishId,
    Disconnected,
}

impl Rejection {
    pub fn response(&self) -> (u16, &'static str) {
        match self {
            Self::Disabled => (503, "Scheduled posting is not enabled"),
            Self::Unauthorized => (401, "Unauthorized"),
            Self::Unconfigured(Provider::Instagram) => (503, "Instagram posting is not configured"),
            Self::Unconfigured(Provider::TikTok) => (503, "TikTok posting is not configured"),
            Self::Multipart => (400, "Expected a multipart form body"),
            Self::CrossOrigin => (403, "Cross-origin request refused"),
            Self::InvalidJson => (400, "Invalid JSON body"),
            Self::MissingContainer => (400, "containerId is required"),
            Self::MissingPublishId => (400, "publishId is required"),
            Self::Disconnected => (409, "TikTok is not connected"),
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

pub fn manual_origin(same_origin: bool) -> Option<Rejection> {
    (!same_origin).then_some(Rejection::CrossOrigin)
}

pub enum ManualRequest {
    Post(Provider),
    Status { publish_id_length: usize },
}

pub fn prepare_manual<E>(
    request: ManualRequest,
    configure: impl FnOnce() -> Result<bool, E>,
) -> Result<Option<Rejection>, E> {
    let provider = match request {
        ManualRequest::Post(provider) => provider,
        ManualRequest::Status {
            publish_id_length: 0,
        } => return Ok(Some(Rejection::MissingPublishId)),
        ManualRequest::Status { .. } => Provider::TikTok,
    };
    Ok((!configure()?).then_some(Rejection::Unconfigured(provider)))
}

pub fn manual_finish(trimmed_length: Option<usize>) -> Option<Rejection> {
    match trimmed_length {
        None => Some(Rejection::InvalidJson),
        Some(0) => Some(Rejection::MissingContainer),
        Some(_) => None,
    }
}

pub fn manual_connection(usable: bool) -> Option<Rejection> {
    (!usable).then_some(Rejection::Disconnected)
}
