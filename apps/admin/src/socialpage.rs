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

pub fn callback_message(key: &str) -> Option<&'static str> {
    CALLBACK_ERRORS
        .iter()
        .find_map(|&(code, message)| (code == key).then_some(message))
}

pub enum Child<T> {
    Empty,
    Text(&'static str),
    Element(T),
}

pub fn page<T, E>(
    error: Option<T>,
    connected: Option<T>,
    tiktok: T,
    instagram: T,
    mut create: impl FnMut(&'static str, &[(&'static str, &'static str)], Vec<Child<T>>) -> Result<T, E>,
) -> Result<T, E> {
    use Child::{Element, Text};
    let heading = create(
        "h1",
        &[("className", "text-2xl font-medium tracking-tight text-ink")],
        vec![Text("Social")],
    )?;
    let audit = create(
        "Link",
        &[("href", "/audit"), ("className", "yc-auth-link-brand")],
        vec![Text("audit log")],
    )?;
    let intro = create(
        "p",
        &[("className", "mt-1 text-sm text-ink-3")],
        vec![
            Text("Post to the Yosemite Crew social accounts. Every post is recorded in the"),
            Text(" "),
            Element(audit),
            Text("."),
        ],
    )?;
    let header = create("header", &[], vec![Element(heading), Element(intro)])?;

    let alert = if let Some(message) = error {
        Element(create(
            "p",
            &[
                ("role", "alert"),
                (
                    "className",
                    "rounded-xl border border-danger-600 bg-danger-100 px-4 py-3 text-sm text-danger-700",
                ),
            ],
            vec![Element(message)],
        )?)
    } else {
        Child::Empty
    };
    let status = if let Some(message) = connected {
        Element(create(
            "p",
            &[
                ("role", "status"),
                (
                    "className",
                    "rounded-xl border border-line bg-raised px-4 py-3 text-sm text-ink-2",
                ),
            ],
            vec![Element(message)],
        )?)
    } else {
        Child::Empty
    };
    let items = vec![
        Element(header),
        alert,
        status,
        Element(tiktok),
        Element(instagram),
    ];
    create(
        "div",
        &[("className", "mx-auto flex w-full max-w-2xl flex-col gap-6")],
        items,
    )
}
