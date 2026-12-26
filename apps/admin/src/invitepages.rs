use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Expired,
    Revoked,
    Used,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
    pub label: &'static str,
    pub can_revoke: bool,
    pub closed_message: Option<&'static str>,
}

pub fn presentation(status: Status) -> Presentation {
    let (label, closed_message) = match status {
        Status::Pending => ("Pending", None),
        Status::Expired => (
            "Expired",
            Some("This invite link has expired. Ask a super-admin to generate a new one."),
        ),
        Status::Revoked => ("Revoked", Some("This invite link has been revoked.")),
        Status::Used => ("Used", Some("This invite has already been accepted.")),
    };
    Presentation {
        label,
        can_revoke: matches!(status, Status::Pending),
        closed_message,
    }
}
