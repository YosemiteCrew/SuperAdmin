use crate::publicintake::{self, Check, Gate, Plan, Reply};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn intake_gate(cx: &mut FunctionContext) -> NeonResult<Json<Gate>> {
    let allowed = cx.argument::<JsBoolean>(0)?.value(cx);
    publicintake::gate(allowed, |check| {
        let index = match check {
            Check::Configured => 1,
            Check::Matches => 2,
        };
        let callback = cx.argument::<JsFunction>(index)?;
        let receiver = cx.undefined();
        let value = callback.call(cx, receiver, [] as [Handle<JsValue>; 0])?;
        Ok(value.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
    })
    .map(Json)
}

#[neon::export]
fn intake_retry_seconds(remaining_ms: f64) -> f64 {
    publicintake::retry_seconds(remaining_ms)
}

#[neon::export]
fn intake_invalid_json() -> Json<Reply> {
    Json(publicintake::invalid_json())
}

#[neon::export]
fn contact_plan(trapped: bool, valid: bool) -> Json<Plan> {
    Json(publicintake::contact(trapped, valid))
}

#[neon::export]
fn consent_plan(valid: bool) -> Json<Plan> {
    Json(publicintake::consent(valid))
}

#[neon::export]
fn intake_finish(conflict: bool) -> Json<Reply> {
    Json(publicintake::finish(conflict))
}
