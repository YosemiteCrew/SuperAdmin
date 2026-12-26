use super::{export_row, number};
use crate::statistics::{self, Settings};
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::Value;

#[neon::export]
fn statistics_expired(age_ms: f64) -> bool {
    statistics::expired(age_ms)
}

#[neon::export]
fn statistics_signup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let total = cx.argument::<JsValue>(0)?;
    let latest = cx.argument::<JsValue>(1)?;
    let this = cx.undefined();
    let present = match number(cx, latest) {
        Some(millis) => statistics::has_timestamp(millis),
        None => cx
            .global::<JsFunction>("Boolean")?
            .call(cx, this, [latest])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx),
    };
    let fields = statistics::signup(total, present, cx.null().upcast(), || {
        cx.argument::<JsFunction>(2)?.call(cx, this, [latest])
    })?;
    export_row(cx, fields)
}

#[neon::export]
fn statistics_success() -> Json<Settings> {
    Json(statistics::success())
}

#[neon::export]
fn statistics_unavailable() -> Json<(Value, Settings)> {
    Json(statistics::unavailable())
}
