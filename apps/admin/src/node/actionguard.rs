use crate::actionguard::{Decision, Stage, action_guard as decide};
use neon::types::extract::Json;

#[neon::export]
fn action_guard(checks: Json<Vec<(Stage, bool)>>) -> Json<Decision> {
    Json(decide(&checks.0))
}
