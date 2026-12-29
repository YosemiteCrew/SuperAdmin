use crate::corroboration::{self, Check, Signal, Verdict};
use neon::prelude::*;
use neon::types::extract::Json;
use std::collections::BTreeMap;

#[neon::export]
fn structural_checks(cx: &mut FunctionContext) -> NeonResult<Json<[Check; 5]>> {
    let org = cx.argument::<JsObject>(0)?;
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let this = cx.undefined();
    let truthy = |cx: &mut FunctionContext, value: Handle<JsValue>| {
        Ok(boolean
            .call(cx, this, [value])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    };
    corroboration::structural_checks(|key| {
        let value = org.get_value(cx, key)?;
        if key != "address" {
            return truthy(cx, value);
        }
        let Ok(address) = value.downcast::<JsObject, _>(cx) else {
            return Ok(false);
        };
        corroboration::has_address(|field| {
            let item = address.get_value(cx, field)?;
            truthy(cx, item)
        })
    })
    .map(Json)
}

#[neon::export]
fn plausibility_details() -> Json<BTreeMap<&'static str, Verdict>> {
    Json(corroboration::plausibility_details())
}

#[neon::export]
fn corroboration_level(checks: Json<Vec<Signal>>) -> &'static str {
    corroboration::aggregate(&checks.0)
}
