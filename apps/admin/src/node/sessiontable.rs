use crate::sessiontable;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn session_revoke_all(count: f64, show: bool) -> Json<Option<&'static str>> {
    Json(sessiontable::revoke_all(count, show))
}

#[neon::export]
fn session_body(count: f64) -> Json<sessiontable::Body> {
    Json(sessiontable::body(count))
}

#[neon::export]
fn session_expiry(cx: &mut FunctionContext, remaining_ms: f64) -> NeonResult<String> {
    sessiontable::expiry(remaining_ms, |n| Ok(cx.number(n).to_string(cx)?.value(cx)))
}
