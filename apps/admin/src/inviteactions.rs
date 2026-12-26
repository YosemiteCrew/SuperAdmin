pub const INVALID_EMAIL: &str = "A valid email address is required.";
pub const INVALID_TOKEN: &str = "Invalid invite token.";
pub const WRONG_ACCOUNT: &str = "Sign in with the email address this invitation was sent to.";
pub const UNAVAILABLE: &str = "The super-admin role is unavailable.";
pub const ACCEPT: &str = "/accept-invite?token=";

pub fn looks_like_email(value: &[u16]) -> bool {
    let Some(at) = value.iter().position(|&c| c == b'@' as u16) else {
        return false;
    };
    let domain = &value[at + 1..];
    at != 0
        && domain
            .iter()
            .rposition(|&c| c == b'.' as u16)
            .is_some_and(|dot| dot > 0 && dot + 1 < domain.len())
}

pub fn status_error(status: Option<&str>, conflict: bool) -> Option<&'static str> {
    match status {
        Some("pending") if !conflict => None,
        Some("pending") => Some("The invite status changed. Try again."),
        Some("expired") => {
            Some("This invite link has expired. Ask a super-admin to generate a new one.")
        }
        Some("revoked") => Some("This invite has been revoked."),
        Some("used") => Some("This invite has already been used."),
        _ => Some("Invite not found or already used."),
    }
}

#[derive(Debug, PartialEq)]
pub enum Access {
    Denied(&'static str),
    CheckDevices,
    Claim,
}

pub fn access(disabled: bool, complete: bool, enrolled: Option<bool>) -> Access {
    if disabled {
        return Access::Denied("This account cannot accept invitations. Contact a super-admin.");
    }
    if complete {
        return Access::Claim;
    }
    match enrolled {
        None => Access::CheckDevices,
        Some(false) => Access::Claim,
        Some(true) => {
            Access::Denied("Complete your second factor before accepting this invitation.")
        }
    }
}

pub fn audit(operation: &str) -> Option<(&'static str, &'static str)> {
    match operation {
        "create" => Some(("invite.create", "/invites")),
        "revoke" => Some(("invite.revoke", "/invites")),
        "use" => Some(("invite.use", "/dashboard")),
        _ => None,
    }
}

pub fn grant_error(status: &str) -> Option<&'static str> {
    (status != "OK").then_some(UNAVAILABLE)
}
