use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    CreateToken,
    CheckVerified,
}

pub fn target(found: bool, verified: bool) -> Option<Action> {
    found.then_some(if verified {
        Action::CreateToken
    } else {
        Action::CheckVerified
    })
}

pub fn tenant_index(has_email: bool) -> Option<usize> {
    has_email.then_some(0)
}

pub fn use_default(is_null: bool, is_undefined: bool) -> bool {
    is_null || is_undefined
}

pub fn accepted(status: Option<&str>) -> bool {
    status == Some("OK")
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AfterCheck {
    Unchanged,
    Clear,
}

pub fn after_check(verified: bool) -> AfterCheck {
    if verified {
        AfterCheck::Clear
    } else {
        AfterCheck::Unchanged
    }
}

pub fn changed(results: &[Option<bool>]) -> bool {
    results.contains(&Some(true))
}
