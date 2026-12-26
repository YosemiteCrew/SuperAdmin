pub const CALLBACK_ERRORS: &[(&str, &str)] = &[
    (
        "unconfigured",
        "That network is not configured on this host.",
    ),
    (
        "missing_code",
        "The network did not return an authorization code. Try connecting again.",
    ),
    (
        "state_mismatch",
        "That sign-in link had expired. Start the connection again.",
    ),
    (
        "exchange_failed",
        "The network rejected the authorization. Check the app credentials and retry.",
    ),
    ("access_denied", "The connection was cancelled."),
    (
        "token_without_lifetime",
        "TikTok returned a token that had already expired. Authorize again and approve the permissions on the TikTok page.",
    ),
];

pub fn connected_message(instagram: bool) -> &'static str {
    if instagram {
        "Instagram connected."
    } else {
        "TikTok connected."
    }
}

pub fn load_step(config_stage: bool, present: bool) -> &'static str {
    match (config_stage, present) {
        (true, false) => "unconfigured",
        (true, true) => "read",
        (false, false) => "disconnected",
        (false, true) => "connected",
    }
}

pub fn instagram_card(expires_at: f64, now: f64) -> &'static str {
    if expires_at <= now {
        "lapsed"
    } else {
        "connected"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    TikTok,
    Instagram,
}

impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Self::TikTok => "TikTok",
            Self::Instagram => "Instagram",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::TikTok => "tiktok",
            Self::Instagram => "instagram",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disconnect {
    Unconfigured,
    NotConnected,
    Cleared,
}

impl Disconnect {
    pub fn start(configured: bool) -> Option<Self> {
        (!configured).then_some(Self::Unconfigured)
    }

    pub fn finish(cleared: bool) -> Self {
        if cleared {
            Self::Cleared
        } else {
            Self::NotConnected
        }
    }

    pub fn audit(self) -> bool {
        self == Self::Cleared
    }

    pub fn message(self, network: Network) -> String {
        let detail = match self {
            Self::Unconfigured => "posting is not configured on this host.",
            Self::NotConnected => "is not connected.",
            Self::Cleared => "has been disconnected.",
        };
        format!("{} {detail}", network.name())
    }
}
