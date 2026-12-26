use serde::Serialize;

#[derive(Clone, Copy)]
pub enum Provider {
    Instagram,
    TikTok,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub path: &'static str,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: &'static str,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Start {
    Refuse {
        error: &'static str,
        status: u16,
    },
    Begin {
        cookie: Options,
        pkce: bool,
        unavailable: &'static str,
        status: u16,
    },
}

#[derive(Serialize)]
pub struct Success {
    pub connected: &'static str,
}

#[derive(Serialize)]
pub struct Failure {
    pub error: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Completion {
    pub path: &'static str,
    pub success: Success,
    pub unconfigured: Failure,
    pub mismatch: Failure,
    pub action: &'static str,
    pub target_type: &'static str,
    pub prefix: &'static str,
    pub label: &'static str,
    pub failure: &'static str,
    pub exchange_error: Failure,
}

impl Provider {
    fn path(self) -> &'static str {
        match self {
            Self::Instagram => "/api/social/instagram",
            Self::TikTok => "/api/social/tiktok",
        }
    }

    pub fn start(self, same_origin: bool) -> Start {
        if !same_origin {
            return Start::Refuse {
                error: "Cross-origin request refused",
                status: 403,
            };
        }
        Start::Begin {
            cookie: Options {
                path: self.path(),
                http_only: true,
                secure: true,
                same_site: "lax",
            },
            pkce: matches!(self, Self::TikTok),
            unavailable: match self {
                Self::Instagram => "Instagram posting is not configured",
                Self::TikTok => "TikTok posting is not configured",
            },
            status: 503,
        }
    }

    pub fn completion(self) -> Completion {
        let (success, prefix, label, failure) = match self {
            Self::Instagram => (
                "instagram",
                "instagram:",
                "Instagram",
                "Instagram authorization failed",
            ),
            Self::TikTok => ("1", "tiktok:", "TikTok", "TikTok authorization failed"),
        };
        Completion {
            path: self.path(),
            success: Success { connected: success },
            unconfigured: Failure {
                error: "unconfigured",
            },
            mismatch: Failure {
                error: "state_mismatch",
            },
            action: "social.connect",
            target_type: "social_account",
            prefix,
            label,
            failure,
            exchange_error: Failure {
                error: "exchange_failed",
            },
        }
    }
}

pub fn query(code_present: bool, state_present: bool) -> Option<&'static str> {
    (!(code_present && state_present)).then_some("missing_code")
}

pub fn lifetime(seconds: f64) -> Option<&'static str> {
    (seconds <= 0.0).then_some("token_without_lifetime")
}

pub fn expiry(now: f64, seconds: f64) -> f64 {
    now + seconds * 1000.0
}
