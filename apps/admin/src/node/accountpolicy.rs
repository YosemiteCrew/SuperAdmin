use crate::accountpolicy;
use neon::types::extract::Json;

#[neon::export]
fn bootstrap_policy(
    available: bool,
    configured: bool,
    verified: bool,
) -> Json<accountpolicy::BootstrapPolicy> {
    Json(accountpolicy::bootstrap_policy(
        available, configured, verified,
    ))
}

#[neon::export]
fn can_change_account(same_account: bool, protected: bool) -> bool {
    accountpolicy::can_change_account(same_account, protected)
}

#[neon::export]
fn check_role_holders(ok: bool, count: f64) -> bool {
    accountpolicy::check_role_holders(ok, count)
}

#[neon::export]
fn has_confirmed_holder(checks: Json<Vec<bool>>) -> bool {
    accountpolicy::has_confirmed_holder(&checks.0)
}
