use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Disable,
    Enable,
    Verify,
    Unverify,
    RevokeSession,
    RevokeAll,
    ResetMfa,
    Grant,
    Revoke,
    Export,
}

impl Action {
    pub fn accepts(self, length: Option<usize>, is_actor: bool) -> bool {
        match (self, length) {
            (_, None) => false,
            (Self::RevokeAll, _) => true,
            (_, Some(0)) => false,
            (Self::Disable, _) => !is_actor,
            _ => true,
        }
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Outcome {
    Bootstrap { protected: bool },
    Disabled { changed: bool },
    Metadata { numeric: bool },
    Email { verified: bool, changed: bool },
    Session { found: bool },
    Revoked { revoked: bool },
    Sessions { count: usize },
    Mfa { removed: bool, sessions: bool },
    Granted { ok: bool, already_held: bool },
    Permission { allowed: bool },
    Removed { ok: bool, held: bool },
    AdminRemoved { ok: bool, held: bool },
    Bundle { found: bool },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Plan {
    Stop,
    Disable,
    RevokeSession,
    RemoveRole,
    Complete { effects: Vec<Effect> },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Effect {
    Enable,
    Audit { action: &'static str },
    RevokeAll,
    Detail { prefix: &'static str },
    Refresh { path: &'static str },
    Download { indent: usize },
}

impl Outcome {
    pub fn plan(self) -> Plan {
        use Outcome::*;
        let (event, changed) = match &self {
            Bootstrap { protected } => {
                return if *protected {
                    Plan::Stop
                } else {
                    Plan::Disable
                };
            }
            Disabled { changed } => ("user.disable", *changed),
            Metadata { numeric } => ("user.enable", *numeric),
            Email { verified, changed } => (
                if *verified {
                    "user.email_verify"
                } else {
                    "user.email_unverify"
                },
                *changed,
            ),
            Session { found } => {
                return if *found {
                    Plan::RevokeSession
                } else {
                    Plan::Stop
                };
            }
            Revoked { revoked: false } | Bundle { found: false } => return Plan::Stop,
            Revoked { revoked: true } => ("user.session_revoke", true),
            Sessions { count } => ("user.session_revoke_all", *count > 0),
            Mfa { removed, sessions } => ("user.mfa_reset", *removed || *sessions),
            Granted { ok, already_held } => ("role.grant", *ok && !already_held),
            Permission { allowed } => {
                return if *allowed {
                    Plan::RemoveRole
                } else {
                    Plan::Stop
                };
            }
            Removed { ok, held } | AdminRemoved { ok, held } => ("role.revoke", *ok && *held),
            Bundle { found: true } => ("user.data_export", true),
        };
        let mut effects = Vec::new();
        if matches!(self, Metadata { numeric: true }) {
            effects.push(Effect::Enable);
        }
        if changed {
            effects.push(Effect::Audit { action: event });
        }
        // An unchanged disable still retries a previously failed revocation.
        if matches!(self, Disabled { .. }) {
            effects.push(Effect::RevokeAll);
        }
        if matches!(self, AdminRemoved { .. }) {
            effects.push(Effect::Refresh { path: "/admins" });
        }
        if matches!(self, Bundle { .. }) {
            effects.push(Effect::Download { indent: 2 });
        } else {
            effects.push(Effect::Detail { prefix: "/users/" });
            if matches!(self, Revoked { .. }) {
                effects.push(Effect::Refresh { path: "/settings" });
            }
        }
        Plan::Complete { effects }
    }
}
