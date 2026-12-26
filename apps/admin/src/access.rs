pub fn account_state(scope: &str, disabled: Option<bool>, retried: bool) -> &'static str {
    match (disabled, scope, retried) {
        (Some(false), "signin" | "page" | "mutation", _) | (None, "page", _) => "active",
        (None, "signin", false) => "retry",
        _ => "blocked",
    }
}

pub fn disable_change(disabled: bool, rejected: bool) -> &'static str {
    match (disabled, rejected) {
        (false, _) => "disable",
        (true, true) => "manual",
        (true, false) => "unchanged",
    }
}

pub const LOCAL_ORIGIN: &str = "https://internal.invalid";

pub fn invite_allowed(origin: &str, path: &str, has_token: bool) -> bool {
    origin == LOCAL_ORIGIN && path == "/accept-invite" && has_token
}
