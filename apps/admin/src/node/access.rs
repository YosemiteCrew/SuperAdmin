use crate::access;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn account_state(cx: &mut FunctionContext) -> NeonResult<&'static str> {
    let scope = cx.argument::<JsString>(0)?.value(cx);
    let metadata = cx.argument::<JsValue>(1)?;
    let retried = cx.argument::<JsBoolean>(2)?.value(cx);
    let disabled = match metadata.downcast::<JsObject, _>(cx) {
        Ok(object) => Some(object.get_value(cx, "disabledAt")?.is_a::<JsNumber, _>(cx)),
        Err(_) => None,
    };
    Ok(access::account_state(&scope, disabled, retried))
}

#[neon::export]
fn disable_change(cx: &mut FunctionContext) -> NeonResult<&'static str> {
    let meta = cx.argument::<JsObject>(0)?;
    let disabled = meta.get_value(cx, "disabledAt")?.is_a::<JsNumber, _>(cx);
    let rejected = disabled
        && meta
            .get_value(cx, "rejectionDisabled")?
            .downcast::<JsBoolean, _>(cx)
            .is_ok_and(|v| v.value(cx));
    Ok(access::disable_change(disabled, rejected))
}

#[neon::export]
fn is_mfa_complete(cx: &mut FunctionContext) -> NeonResult<bool> {
    let payload = cx.argument::<JsObject>(0)?;
    let factor = payload.get_value(cx, "st-mfa")?;
    if factor.is_a::<JsFunction, _>(cx) {
        return Ok(false);
    }
    let Ok(factor) = factor.downcast::<JsObject, _>(cx) else {
        return Ok(false);
    };
    let flag = factor.get_value(cx, "v")?;
    Ok(flag.downcast::<JsBoolean, _>(cx).is_ok_and(|v| v.value(cx)))
}

#[neon::export]
fn invite_return_to(cx: &mut FunctionContext) -> NeonResult<Json<Option<String>>> {
    let Some(value) = cx.argument_opt(0).filter(|v| v.is_a::<JsString, _>(cx)) else {
        return Ok(Json(None));
    };
    let parsed = cx.try_catch(|cx| {
        let constructor = cx.global::<JsFunction>("URL")?;
        let base = cx.string(access::LOCAL_ORIGIN);
        let url = constructor.construct(cx, [value, base.upcast()])?;
        let origin = url.get::<JsString, _, _>(cx, "origin")?.value(cx);
        let path = url.get::<JsString, _, _>(cx, "pathname")?.value(cx);
        let params = url.get::<JsObject, _, _>(cx, "searchParams")?;
        let get = params.get::<JsFunction, _, _>(cx, "get")?;
        let name = cx.string("token");
        let token = get.call(cx, params, [name.upcast()])?;
        if !access::invite_allowed(
            &origin,
            &path,
            token
                .downcast::<JsString, _>(cx)
                .is_ok_and(|s| s.size(cx) > 0),
        ) {
            return Ok(None);
        }
        let encode = cx.global::<JsFunction>("encodeURIComponent")?;
        let this = cx.undefined();
        let encoded = encode
            .call(cx, this, [token])?
            .downcast_or_throw::<JsString, _>(cx)?
            .value(cx);
        Ok(Some(format!("/accept-invite?token={encoded}")))
    });
    Ok(Json(parsed.unwrap_or_default()))
}
