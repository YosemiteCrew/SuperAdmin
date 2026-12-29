use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct BootstrapPolicy {
    pub protected: bool,
    pub confirmed: bool,
}

pub fn bootstrap_policy(available: bool, configured: bool, verified: bool) -> BootstrapPolicy {
    let confirmed = available && configured && verified;
    BootstrapPolicy {
        protected: !available || confirmed,
        confirmed,
    }
}

pub fn can_change_account(same_account: bool, protected: bool) -> bool {
    !same_account && !protected
}

pub fn check_role_holders(ok: bool, count: f64) -> bool {
    ok && (count.is_nan() || count > 1.0)
}

pub fn has_confirmed_holder(checks: &[bool]) -> bool {
    checks.contains(&true)
}
