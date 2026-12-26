pub fn clear_session<E>(
    mut remove: impl FnMut(&'static str) -> Result<(), E>,
) -> Result<&'static str, E> {
    for name in [
        "sAccessToken",
        "sRefreshToken",
        "sFrontToken",
        "sAntiCsrf",
        "st-last-access-token-update",
    ] {
        remove(name)?;
    }
    Ok("/auth")
}

pub const RECIPE: &str = "emailpassword";
pub const SETTINGS: &str = "/settings";
pub const ACTION: &str = "user.email_change";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Invalid,
    NoLogin,
    Unchanged,
    InUse,
    NotAllowed,
    Failed,
    Updated,
}

impl Outcome {
    pub fn message(self) -> &'static str {
        match self {
            Self::Invalid => "Enter a valid email address.",
            Self::NoLogin => "This account has no email/password login to update.",
            Self::Unchanged => "That is already your email address.",
            Self::InUse => "That email is already in use by another account.",
            Self::NotAllowed => "Email change is not allowed for this account.",
            Self::Failed => "Could not update your email. Please try again.",
            Self::Updated => "Email updated. Please verify your new address.",
        }
    }
}

pub fn provider_outcome<E>(
    mut matches: impl FnMut(&'static str) -> Result<bool, E>,
) -> Result<Outcome, E> {
    if matches("EMAIL_ALREADY_EXISTS_ERROR")? {
        Ok(Outcome::InUse)
    } else if matches("EMAIL_CHANGE_NOT_ALLOWED_ERROR")? {
        Ok(Outcome::NotAllowed)
    } else if matches("OK")? {
        Ok(Outcome::Updated)
    } else {
        Ok(Outcome::Failed)
    }
}
