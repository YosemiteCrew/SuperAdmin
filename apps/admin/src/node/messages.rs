use crate::messages;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn message_settings(empty: bool, valid: bool, checked: bool) -> Json<serde_json::Value> {
    Json(match messages::settings(empty, valid, checked) {
        Ok(settings) => serde_json::json!(settings),
        Err(error) => serde_json::json!({ "error": error }),
    })
}

#[neon::export]
fn message_test(valid: bool) -> Json<messages::SendPlan> {
    Json(messages::test(valid))
}

#[neon::export]
fn message_broadcast(units: f64) -> Json<messages::SendPlan> {
    Json(messages::broadcast(units))
}

#[neon::export]
fn message_defaults(string_target: bool, boolean_events: bool) -> Json<Option<messages::Defaults>> {
    Json(messages::defaults(string_target, boolean_events))
}

#[neon::export]
fn message_delivery(
    cx: &mut FunctionContext,
    configured: bool,
    automatic: bool,
    enabled: bool,
) -> NeonResult<bool> {
    match messages::delivery(configured, automatic, enabled) {
        Ok(send) => Ok(send),
        Err(error) => cx.throw_error(error),
    }
}

#[neon::export]
fn invalid_message_target() -> String {
    messages::INVALID.into()
}

#[neon::export]
fn message_failure(ok: bool) -> Json<Option<&'static str>> {
    Json(messages::failure_prefix(ok))
}
