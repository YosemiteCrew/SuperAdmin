use crate::useractions::{Action, Outcome, Plan};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn accepts_user_target(cx: &mut FunctionContext, action: Json<Action>) -> NeonResult<bool> {
    let target = cx.argument::<JsValue>(1)?;
    let actor = cx.argument::<JsValue>(2)?;
    let length = target
        .downcast::<JsString, _>(cx)
        .ok()
        .map(|s| s.size_utf16(cx));
    Ok(action.0.accepts(length, target.strict_equals(cx, actor)))
}

#[neon::export]
fn plan_user_action(outcome: Json<Outcome>) -> Json<Plan> {
    Json(outcome.0.plan())
}
