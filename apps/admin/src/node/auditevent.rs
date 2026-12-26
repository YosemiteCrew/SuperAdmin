use crate::auditevent;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn audit_history_limit() -> f64 {
    auditevent::LIMIT as f64
}

#[neon::export]
fn audit_history(size: f64, limit: f64) -> Json<(bool, usize)> {
    Json(auditevent::history(size as usize, limit))
}

#[neon::export]
fn valid_audit_event(cx: &mut FunctionContext) -> NeonResult<bool> {
    let kind = cx.argument::<JsString>(0)?.value(cx);
    let read = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    auditevent::valid(&kind, |field, expected| {
        let key = cx.string(field);
        let check = cx.string(expected);
        Ok(read
            .call(cx, this, [key.upcast(), check.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })
}

#[neon::export]
fn audit_resolvers() -> Json<[(&'static str, &'static str); 6]> {
    Json(auditevent::RESOLVERS)
}

#[neon::export]
fn present_audit_event(cx: &mut FunctionContext) -> NeonResult<()> {
    let describe = cx.argument::<JsBoolean>(0)?.value(cx);
    let run = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    auditevent::present(describe, |step| {
        let key = cx.string(step);
        Ok(run
            .call(cx, this, [key.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })
}
