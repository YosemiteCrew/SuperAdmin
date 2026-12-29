use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Session,
    Present,
    Panel,
    Mfa,
    Role,
    Enabled,
    Lookup,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Decision {
    Check { next: Stage },
    Deny { status: u16, error: &'static str },
}

pub fn action_guard(checks: &[(Stage, bool)]) -> Decision {
    use Decision::{Check, Deny};
    use Stage::*;

    let mut next = Session;
    for &(stage, passed) in checks {
        if stage != next {
            return Deny {
                status: 500,
                error: "Session error",
            };
        }
        let (following, status, error) = match stage {
            Session => (Present, 500, "Session error"),
            Present => (Panel, 401, "Unauthorized"),
            Panel => (Mfa, 401, "Unauthorized"),
            Mfa => (Role, 403, "Second factor required"),
            Role => (Enabled, 403, "Forbidden"),
            Enabled => (Lookup, 403, "Account disabled"),
            Lookup => {
                return Deny {
                    status: 500,
                    error: "Session error",
                };
            }
        };
        if !passed {
            return Deny { status, error };
        }
        next = following;
    }
    Check { next }
}
