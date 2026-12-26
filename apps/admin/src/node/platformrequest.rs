use crate::platformrequest as platform;
use neon::prelude::*;

#[neon::export]
fn platform_environment(cx: &mut FunctionContext) -> NeonResult<f64> {
    if cx.is_empty() {
        return Ok(platform::DEFAULT as f64);
    }
    let repeated = cx.argument::<JsBoolean>(0)?.value(cx);
    let lookup = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    platform::environment(repeated, |index| {
        let key = match index {
            Some(i) => cx.number(i as f64).upcast::<JsValue>(),
            None => cx.null().upcast(),
        };
        Ok(lookup
            .call(cx, this, [key])?
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx))
    })
    .map(|i| i as f64)
}

#[neon::export]
fn platform_parameter(index: f64) -> Option<&'static str> {
    platform::parameter(index)
}

#[neon::export]
fn platform_request<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let verb = cx.argument::<JsString>(0)?.value(cx);
    let base = cx.argument::<JsBoolean>(1)?.value(cx);
    let body = cx.argument::<JsBoolean>(2)?.value(cx);
    let Some(plan) = platform::plan(&verb, base, body) else {
        return cx.throw_type_error("Unknown HTTP method");
    };
    let result = cx.empty_object();
    let method = cx.string(plan.method);
    let content = cx.string(plan.content_type);
    let default = cx.boolean(plan.use_default);
    let serialize = cx.boolean(plan.serialize);
    result.set(cx, "method", method)?;
    result.set(cx, "contentType", content)?;
    result.set(cx, "useDefault", default)?;
    result.set(cx, "serialize", serialize)?;
    Ok(result)
}

#[neon::export]
fn platform_error_prefix(ok: bool) -> Option<&'static str> {
    platform::error_prefix(ok)
}
