use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Gate {
    Limited { status: u16, message: &'static str },
    Unconfigured { status: u16 },
    Unauthorized { status: u16, message: &'static str },
    Read,
}

#[derive(Debug, PartialEq)]
pub enum Check {
    Configured,
    Matches,
}

pub fn gate<E>(allowed: bool, mut check: impl FnMut(Check) -> Result<bool, E>) -> Result<Gate, E> {
    Ok(if !allowed {
        Gate::Limited {
            status: 429,
            message: "Too many requests",
        }
    } else if !check(Check::Configured)? {
        Gate::Unconfigured { status: 503 }
    } else if !check(Check::Matches)? {
        Gate::Unauthorized {
            status: 401,
            message: "Unauthorized",
        }
    } else {
        Gate::Read
    })
}

pub fn retry_seconds(remaining_ms: f64) -> f64 {
    (remaining_ms / 1000.0).ceil()
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Body {
    Success { ok: bool },
    Error { message: &'static str },
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Reply {
    pub status: u16,
    pub body: Body,
}

fn error(status: u16, message: &'static str) -> Reply {
    Reply {
        status,
        body: Body::Error { message },
    }
}

pub fn invalid_json() -> Reply {
    error(400, "Invalid JSON body")
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Plan {
    Respond { reply: Reply },
    Record,
    Append,
}

pub fn contact(trapped: bool, valid: bool) -> Plan {
    if trapped {
        Plan::Respond {
            reply: finish(false),
        }
    } else if valid {
        Plan::Record
    } else {
        Plan::Respond {
            reply: error(400, "A valid email and message are required"),
        }
    }
}

pub fn consent(valid: bool) -> Plan {
    if valid {
        Plan::Append
    } else {
        Plan::Respond {
            reply: error(
                400,
                "A consentId, a valid source, and at least one category decision are required",
            ),
        }
    }
}

pub fn finish(conflict: bool) -> Reply {
    if conflict {
        error(
            409,
            "This submission id is already recorded with different content",
        )
    } else {
        Reply {
            status: 200,
            body: Body::Success { ok: true },
        }
    }
}
