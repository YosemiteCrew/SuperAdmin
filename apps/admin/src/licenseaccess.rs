use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Bearer,
    Verify,
    Unrevoked,
    Organization,
    Domain,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Decision {
    Lookup,
    Accept,
    Deny { status: u16, error: &'static str },
}

const UNAUTHORIZED: Decision = Decision::Deny {
    status: 401,
    error: "Unauthorized",
};

pub fn lookup<E>(
    configured: bool,
    mut check: impl FnMut(Check) -> Result<bool, E>,
) -> Result<Decision, E> {
    if !configured {
        return Ok(Decision::Deny {
            status: 503,
            error: "AP signing not configured",
        });
    }
    if !check(Check::Bearer)? || !check(Check::Verify)? {
        return Ok(UNAUTHORIZED);
    }
    Ok(Decision::Lookup)
}

pub fn authorize<E>(
    found: bool,
    mut check: impl FnMut(Check) -> Result<bool, E>,
) -> Result<Decision, E> {
    if !found || !check(Check::Unrevoked)? || !check(Check::Organization)? || !check(Check::Domain)?
    {
        return Ok(UNAUTHORIZED);
    }
    Ok(Decision::Accept)
}
