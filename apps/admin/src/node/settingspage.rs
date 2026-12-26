use crate::settingspage;
use neon::types::extract::Json;

#[neon::export]
fn settings_session_indices(present: Json<Vec<bool>>) -> Json<Vec<usize>> {
    Json(settingspage::session_indices(&present.0))
}

#[neon::export]
fn settings_device_label(verified: Json<Option<usize>>) -> String {
    settingspage::device_label(verified.0)
}

#[neon::export]
fn settings_admin_label(count: f64) -> &'static str {
    settingspage::admin_label(count)
}

#[neon::export]
fn settings_bootstrap_placeholder(count: f64) -> Json<Option<&'static str>> {
    Json(settingspage::bootstrap_placeholder(count))
}
