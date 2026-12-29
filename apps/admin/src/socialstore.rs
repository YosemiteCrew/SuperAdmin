#[derive(Clone, Copy)]
pub enum Provider {
    TikTok,
    Instagram,
}

#[derive(Debug, PartialEq)]
pub enum Renewal {
    Keep,
    Renew,
    Reconnect,
}

impl Provider {
    pub fn valid<E>(
        self,
        mut field_type: impl FnMut(&str) -> Result<String, E>,
    ) -> Result<bool, E> {
        let fields: &[(&str, &str)] = match self {
            Self::TikTok => &[
                ("openId", "string"),
                ("accessToken", "string"),
                ("refreshToken", "string"),
                ("expiresAt", "number"),
                ("refreshExpiresAt", "number"),
            ],
            Self::Instagram => &[
                ("userId", "string"),
                ("username", "string"),
                ("accessToken", "string"),
                ("expiresAt", "number"),
            ],
        };
        for &(field, expected) in fields {
            if field_type(field)? != expected {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn renewal<E>(
        self,
        remaining_ms: f64,
        expired: impl FnOnce(&str) -> Result<bool, E>,
    ) -> Result<Renewal, E> {
        let (margin_ms, deadline) = match self {
            Self::TikTok => (300_000.0, "refreshExpiresAt"),
            Self::Instagram => (604_800_000.0, "expiresAt"),
        };
        Ok(if remaining_ms > margin_ms {
            Renewal::Keep
        } else if expired(deadline)? {
            Renewal::Reconnect
        } else {
            Renewal::Renew
        })
    }

    pub fn keep_after_failure(self) -> bool {
        matches!(self, Self::Instagram)
    }

    pub fn replace(self, field: &str, supplied: bool) -> bool {
        (matches!(self, Self::TikTok) && field == "accessToken") || supplied
    }
}

// Even malformed entries can be cleared. Only nonempty strings can be opened.
pub fn stored(clear: bool, absent: bool, string_length: f64) -> bool {
    if clear { !absent } else { string_length > 0.0 }
}

pub fn duration_ms(seconds: f64) -> f64 {
    seconds * 1_000.0
}
