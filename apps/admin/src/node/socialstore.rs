use crate::socialstore::{self, Provider, Renewal};
use neon::prelude::*;

fn provider(cx: &mut FunctionContext) -> NeonResult<Provider> {
    match cx.argument::<JsString>(0)?.value(cx).as_str() {
        "tiktok" => Ok(Provider::TikTok),
        "instagram" => Ok(Provider::Instagram),
        _ => cx.throw_type_error("Unknown social provider"),
    }
}

#[neon::export]
fn social_stored(clear: bool, absent: bool, length: f64) -> bool {
    socialstore::stored(clear, absent, length)
}

#[neon::export]
fn social_valid<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsBoolean> {
    let inspect = cx.argument::<JsFunction>(1)?;
    let valid = provider(cx)?.valid(|name| -> NeonResult<String> {
        let key = cx.string(name);
        let receiver = cx.undefined();
        let kind = inspect.call(cx, receiver, [key.upcast()])?;
        Ok(kind.downcast_or_throw::<JsString, _>(cx)?.value(cx))
    })?;
    Ok(cx.boolean(valid))
}

#[neon::export]
fn social_renewal<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let remaining = cx.argument::<JsNumber>(1)?.value(cx);
    let decision = provider(cx)?.renewal(remaining, |name| -> NeonResult<bool> {
        let expired = cx.argument::<JsFunction>(2)?;
        let key = cx.string(name);
        let receiver = cx.undefined();
        let result = expired.call(cx, receiver, [key.upcast()])?;
        Ok(result.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
    })?;
    Ok(cx.string(match decision {
        Renewal::Keep => "keep",
        Renewal::Renew => "renew",
        Renewal::Reconnect => "reconnect",
    }))
}

#[neon::export]
fn social_keep_after_failure<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsBoolean> {
    let keep = provider(cx)?.keep_after_failure();
    Ok(cx.boolean(keep))
}

#[neon::export]
fn social_replace<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsBoolean> {
    let field = cx.argument::<JsString>(1)?.value(cx);
    let supplied = cx.argument::<JsBoolean>(2)?.value(cx);
    let replace = provider(cx)?.replace(&field, supplied);
    Ok(cx.boolean(replace))
}

#[neon::export]
fn social_duration_ms(seconds: f64) -> f64 {
    socialstore::duration_ms(seconds)
}
