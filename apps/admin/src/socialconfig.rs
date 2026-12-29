//! Social network availability and diagnostic ordering.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    TikTok,
    Instagram,
}

impl Network {
    fn labels(self) -> [&'static str; 3] {
        match self {
            Self::TikTok => [
                "TIKTOK_CLIENT_KEY",
                "TIKTOK_CLIENT_SECRET",
                "TIKTOK_REDIRECT_URI",
            ],
            Self::Instagram => [
                "INSTAGRAM_APP_ID",
                "INSTAGRAM_APP_SECRET",
                "INSTAGRAM_REDIRECT_URI",
            ],
        }
    }
}

/// Diagnostics omit the network requirements so every key problem is reported.
pub fn ready(fields: Option<[bool; 3]>, key_present: bool) -> bool {
    key_present && fields.is_none_or(|required| required.into_iter().all(|present| present))
}

pub fn missing(network: Network, fields: [bool; 3], key_usable: bool) -> Vec<&'static str> {
    let mut names = Vec::new();
    for (label, present) in network.labels().into_iter().zip(fields) {
        if !present {
            names.push(label);
        }
    }
    if !key_usable {
        names.push("SOCIAL_TOKEN_KEY");
    }
    names
}
