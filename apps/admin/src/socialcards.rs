use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    Instagram,
    TikTok,
}

#[derive(Serialize)]
pub struct Instructions {
    pub prompt: &'static str,
    pub before: &'static str,
    pub emphasis: &'static str,
    pub after: &'static str,
}

impl Network {
    pub fn fallback(self, named: bool) -> Option<&'static str> {
        if named {
            return None;
        }
        Some(match self {
            Self::Instagram => "the Instagram account",
            Self::TikTok => "the TikTok account",
        })
    }

    pub fn disconnected(self) -> &'static str {
        match self {
            Self::Instagram => {
                "Not connected. Authorize the Yosemite Crew Instagram account to post Reels from here. The credentials are encrypted before they are stored and never leave the server."
            }
            Self::TikTok => {
                "Not connected. Authorize the Yosemite Crew TikTok account to post from here. The credentials are encrypted before they are stored and never leave the server."
            }
        }
    }

    pub fn instructions(self) -> Instructions {
        match self {
            Self::Instagram => Instructions {
                prompt: "Posting is not configured on this host. Set the following and restart the panel:",
                before: "The app id and secret come from the Meta app's Instagram use case, under",
                emphasis: "API setup with Instagram login",
                after: " - they are the Instagram app id, not the Meta app id.",
            },
            Self::TikTok => Instructions {
                prompt: "Posting is not configured on this host. Set the following environment variables and restart the panel:",
                before: "Generate the token key with ",
                emphasis: "openssl rand -hex 32",
                after: ". It encrypts the stored credentials - changing it later forces a reconnect.",
            },
        }
    }
}

#[derive(Serialize)]
pub struct Reel {
    pub fallback: Option<&'static str>,
    pub renewal: &'static str,
    pub lapse: &'static str,
    pub quota: Option<&'static str>,
    pub title: &'static str,
}

pub fn reel(named: bool, limited: bool) -> Reel {
    Reel {
        fallback: Network::Instagram.fallback(named),
        renewal: "The token renews itself in the background and lapses ",
        lapse: "if it ever stops being used.",
        quota: limited.then_some(" posts used in the last 24 hours."),
        title: "New Reel",
    }
}

#[derive(Serialize)]
pub struct Lapsed {
    pub fallback: Option<&'static str>,
    pub notice: &'static str,
}

pub fn lapsed(named: bool) -> Lapsed {
    Lapsed {
        fallback: Network::Instagram.fallback(named),
        notice: ". Nothing can be posted until it is connected again.",
    }
}

#[derive(Serialize)]
pub struct Post {
    pub fallback: Option<&'static str>,
    pub renewal: &'static str,
    pub warning: Option<&'static str>,
    pub title: &'static str,
    pub audience: [&'static str; 0],
    pub disabled: bool,
}

pub fn post(named: bool, creator: bool) -> Post {
    Post {
        fallback: Network::TikTok.fallback(named),
        renewal: "Access token renews automatically; the connection itself expires",
        warning: (!creator).then_some("TikTok did not return this account's posting rules, so only inbox drafts are offered. This usually clears on its own - reload in a minute."),
        title: "New post",
        audience: [],
        disabled: false,
    }
}
