use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(tag = "stage", rename_all = "camelCase", deny_unknown_fields)]
pub enum Evidence {
    Session {
        present: bool,
        failed: bool,
        payload: bool,
    },
    Subject {
        valid: bool,
    },
    Origin {
        matched: bool,
    },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionStep {
    SignIn,
    Retry,
    ReadSubject,
    CheckOrigin,
    ReadFactors,
}

impl Evidence {
    pub fn decide(self) -> SessionStep {
        use SessionStep::*;
        match self {
            Self::Session { present: false, .. } => SignIn,
            Self::Session { failed: true, .. } | Self::Session { payload: false, .. } => Retry,
            Self::Session { .. } => ReadSubject,
            Self::Subject { valid: false } | Self::Origin { matched: false } => Retry,
            Self::Subject { valid: true } => CheckOrigin,
            Self::Origin { matched: true } => ReadFactors,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "stage", rename_all = "camelCase", deny_unknown_fields)]
pub enum RoleEvidence {
    Assigned { held: bool },
    Bootstrap { verified: bool },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RoleStep {
    Confirmed,
    Lookup,
    Grant,
    Denied,
}

impl RoleEvidence {
    pub fn decide(self) -> RoleStep {
        match self {
            Self::Assigned { held: true } => RoleStep::Confirmed,
            Self::Assigned { held: false } => RoleStep::Lookup,
            Self::Bootstrap { verified: true } => RoleStep::Grant,
            Self::Bootstrap { verified: false } => RoleStep::Denied,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "stage", rename_all = "camelCase", deny_unknown_fields)]
pub enum Gate {
    Factors { complete: bool },
    Role { confirmed: bool },
    Account { blocked: bool },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AccessStep {
    Redirect { path: &'static str },
    CheckRole,
    CheckAccount,
    RevokeAndRetry,
    Allow,
}

impl Gate {
    pub fn decide(self) -> AccessStep {
        use AccessStep::*;
        match self {
            Self::Factors { complete: false } => Redirect {
                path: "/auth/mfa/totp",
            },
            Self::Factors { complete: true } => CheckRole,
            Self::Role { confirmed: false } => Redirect { path: "/forbidden" },
            Self::Role { confirmed: true } => CheckAccount,
            Self::Account { blocked: true } => RevokeAndRetry,
            Self::Account { blocked: false } => Allow,
        }
    }
}
