use crate::scheduled::{self, ManualRequest};
use crate::scheduled::{ACTOR, Check, Provider, Rejection, prepare};
use neon::prelude::*;

fn rejection<'a>(
    cx: &mut FunctionContext<'a>,
    reason: Rejection,
    missing_index: usize,
) -> JsResult<'a, JsObject> {
    let (status, message) = reason.response();
    let result = cx.empty_object();
    let body = cx.empty_object();
    body.prop(cx, "error").set(message)?;
    if let Rejection::Unconfigured(_) = reason {
        let missing = cx.argument::<JsFunction>(missing_index)?;
        let receiver = cx.undefined();
        let names = missing.call(cx, receiver, [])?;
        body.set(cx, "missing", names)?;
    }
    result.set(cx, "body", body)?;
    result.prop(cx, "status").set(u32::from(status))?;
    Ok(result)
}

fn provider(cx: &mut FunctionContext) -> NeonResult<Provider> {
    match cx.argument::<JsString>(0)?.value(cx).as_str() {
        "instagram" => Ok(Provider::Instagram),
        "tiktok" => Ok(Provider::TikTok),
        _ => cx.throw_type_error("Unknown scheduled provider"),
    }
}

#[neon::export]
fn scheduled_start<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let provider = provider(cx)?;
    let enabled = cx.argument::<JsBoolean>(1)?.value(cx);
    let denied = prepare(provider, enabled, |header| -> NeonResult<bool> {
        let receiver = cx.undefined();
        let value = match header {
            Check::Verify(name) => {
                let verify = cx.argument::<JsFunction>(2)?;
                let key = cx.string(name);
                verify.call(cx, receiver, [key.upcast()])?
            }
            Check::Configure => cx.argument::<JsFunction>(3)?.call(cx, receiver, [])?,
        };
        Ok(value.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
    })?;
    if let Some(reason) = denied {
        return rejection(cx, reason, 4);
    }
    let result = cx.empty_object();
    let actor = cx.empty_object();
    actor.prop(cx, "actorId").set(ACTOR)?;
    result.set(cx, "actor", actor)?;
    Ok(result)
}

#[neon::export]
fn scheduled_body_error<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    rejection(cx, Rejection::Multipart, 4)
}

#[neon::export]
fn scheduled_container<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let form = cx.argument::<JsObject>(0)?;
    let get = form.get::<JsFunction, _, _>(cx, "get")?;
    let key = cx.string("containerId");
    let value = get.call(cx, form, [key.upcast()])?;
    if value.is_a::<JsString, _>(cx) {
        let trim = cx.argument::<JsFunction>(1)?;
        let receiver = cx.undefined();
        let trimmed = trim
            .call(cx, receiver, [value])?
            .downcast_or_throw::<JsString, _>(cx)?;
        if trimmed.size_utf16(cx) != 0 {
            return Ok(value);
        }
    }
    Ok(cx.null().upcast())
}

#[neon::export]
fn scheduled_reel_url<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let parsed = cx.argument::<JsObject>(0)?;
    let url = parsed.get_value(cx, "videoUrl")?;
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let receiver = cx.undefined();
    if !boolean
        .call(cx, receiver, [url])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx)
    {
        return Ok(cx.null().upcast());
    }
    let request = cx.empty_object();
    let url = parsed.get_value(cx, "videoUrl")?;
    request.set(cx, "videoUrl", url)?;
    let options = parsed.get_value(cx, "options")?;
    request.set(cx, "options", options)?;
    Ok(request.upcast())
}

#[neon::export]
fn scheduled_upload<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let provider = provider(cx)?;
    let parsed = cx.argument::<JsObject>(1)?;
    let bytes = cx.argument::<JsValue>(2)?;
    let request = cx.empty_object();
    request.set(cx, "bytes", bytes)?;
    for &field in provider.upload_fields() {
        let value = parsed.get_value(cx, field)?;
        request.set(cx, field, value)?;
    }
    Ok(request)
}

fn manual_result<'a>(
    cx: &mut FunctionContext<'a>,
    denied: Option<Rejection>,
) -> JsResult<'a, JsValue> {
    match denied {
        Some(reason) => Ok(rejection(cx, reason, 2)?.upcast()),
        None => Ok(cx.null().upcast()),
    }
}

#[neon::export]
fn manual_origin<'a>(cx: &mut FunctionContext<'a>, same_origin: bool) -> JsResult<'a, JsValue> {
    manual_result(cx, scheduled::manual_origin(same_origin))
}

#[neon::export]
fn manual_start<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let request = match cx.argument::<JsValue>(0)?.downcast::<JsNumber, _>(cx) {
        Ok(length) => ManualRequest::Status {
            publish_id_length: length.value(cx) as usize,
        },
        Err(_) => ManualRequest::Post(provider(cx)?),
    };
    let denied = scheduled::prepare_manual(request, || -> NeonResult<bool> {
        let receiver = cx.undefined();
        let configured = cx.argument::<JsFunction>(1)?.call(cx, receiver, [])?;
        Ok(configured.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
    })?;
    manual_result(cx, denied)
}

#[neon::export]
fn manual_finish<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let length = if value.is_a::<JsNull, _>(cx) {
        None
    } else {
        Some(value.downcast_or_throw::<JsNumber, _>(cx)?.value(cx) as usize)
    };
    manual_result(cx, scheduled::manual_finish(length))
}

#[neon::export]
fn manual_connection<'a>(cx: &mut FunctionContext<'a>, usable: bool) -> JsResult<'a, JsValue> {
    manual_result(cx, scheduled::manual_connection(usable))
}

#[neon::export]
fn manual_validation<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let failure = cx.argument::<JsObject>(0)?;
    let body = cx.empty_object();
    let message = failure.get_value(cx, "message")?;
    body.set(cx, "error", message)?;
    let status = failure.get_value(cx, "status")?;
    let result = cx.empty_object();
    result.set(cx, "body", body)?;
    result.set(cx, "status", status)?;
    Ok(result)
}
