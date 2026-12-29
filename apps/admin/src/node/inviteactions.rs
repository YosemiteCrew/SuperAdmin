use crate::inviteactions::{self as actions, Access};
use neon::prelude::*;

fn error<'a>(cx: &mut FunctionContext<'a>, message: &str) -> JsResult<'a, JsValue> {
    let result = cx.empty_object();
    result.prop(cx, "error").set(message)?;
    Ok(result.upcast())
}

#[neon::export]
fn invite_input<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let field = cx.argument::<JsString>(0)?.value(cx);
    let raw = cx.argument::<JsValue>(1)?;
    let receiver = cx.undefined();
    let trimmed = if raw.is_a::<JsString, _>(cx) {
        let trim = cx.argument::<JsFunction>(2)?;
        trim.call(cx, receiver, [raw])?
            .downcast_or_throw::<JsString, _>(cx)?
    } else {
        cx.string("")
    };
    let result = cx.empty_object();
    match field.as_str() {
        "email" => {
            if !actions::looks_like_email(&trimmed.to_utf16(cx)) {
                return error(cx, actions::INVALID_EMAIL);
            }
            result.set(cx, "email", raw)?;
        }
        "inviteId" => {
            if trimmed.size_utf16(cx) == 0 {
                return Ok(cx.null().upcast());
            }
            let actor = cx.argument::<JsValue>(3)?;
            result.set(cx, "inviteId", raw)?;
            result.set(cx, "revokedBy", actor)?;
        }
        "token" => {
            if trimmed.size_utf16(cx) == 0 {
                return error(cx, actions::INVALID_TOKEN);
            }
            let encode = cx.argument::<JsFunction>(3)?;
            let encoded = encode
                .call(cx, receiver, [raw])?
                .downcast_or_throw::<JsString, _>(cx)?;
            let path = format!("{}{}", actions::ACCEPT, encoded.value(cx));
            result.set(cx, "token", raw)?;
            result.prop(cx, "returnTo").set(path)?;
        }
        _ => return cx.throw_type_error("Unknown invite field"),
    }
    Ok(result.upcast())
}

#[neon::export]
fn invite_creation<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let email = cx.argument::<JsValue>(0)?;
    let actor = cx.argument::<JsValue>(1)?;
    let address = cx.argument::<JsValue>(2)?;
    let result = cx.empty_object();
    let fallback = address.is_a::<JsUndefined, _>(cx) || address.is_a::<JsNull, _>(cx);
    result.set(cx, "email", email)?;
    result.set(cx, "createdBy", actor)?;
    result.set(cx, "createdByEmail", if fallback { actor } else { address })?;
    Ok(result)
}

#[neon::export]
fn invite_status_error<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let status = super::string(cx, value);
    let conflict = cx.argument::<JsBoolean>(1)?.value(cx);
    match actions::status_error(status.as_deref(), conflict) {
        Some(message) => error(cx, message),
        None => Ok(cx.null().upcast()),
    }
}

#[neon::export]
fn invite_recipient<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let email = cx.argument::<JsValue>(0)?;
    if let Ok(text) = email.downcast::<JsString, _>(cx)
        && text.size_utf16(cx) == 0
    {
        return error(cx, actions::WRONG_ACCOUNT);
    }
    let normalize = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    let actual = normalize.call(cx, receiver, [email])?;
    let invited = cx.argument::<JsFunction>(2)?.call(cx, receiver, [])?;
    let expected = normalize.call(cx, receiver, [invited])?;
    if !actual.strict_equals(cx, expected) {
        return error(cx, actions::WRONG_ACCOUNT);
    }
    let result = cx.empty_object();
    result.set(cx, "usedByEmail", email)?;
    Ok(result.upcast())
}

#[neon::export]
fn invite_access<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let disabled = cx.argument::<JsBoolean>(0)?.value(cx);
    let complete = cx.argument::<JsBoolean>(1)?.value(cx);
    let enrolled = match cx.argument_opt(2) {
        Some(value) => Some(value.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx)),
        None => None,
    };
    match actions::access(disabled, complete, enrolled) {
        Access::Denied(message) => error(cx, message),
        Access::CheckDevices => Ok(cx.string("devices").upcast()),
        Access::Claim => Ok(cx.string("claim").upcast()),
    }
}

#[neon::export]
fn invite_grant_error<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let status = super::string(cx, value).unwrap_or_default();
    match actions::grant_error(&status) {
        Some(message) => Ok(cx.string(message).upcast()),
        None => Ok(cx.null().upcast()),
    }
}

#[neon::export]
fn invite_audit<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let operation = cx.argument::<JsString>(0)?.value(cx);
    let Some((action, path)) = actions::audit(&operation) else {
        return cx.throw_type_error("Unknown invite action");
    };
    let actor = cx.argument::<JsValue>(1)?;
    let id = cx.argument::<JsValue>(2)?;
    let event = cx.empty_object();
    event.prop(cx, "action").set(action)?;
    event.set(cx, "actorId", actor)?;
    event.prop(cx, "targetType").set("invite")?;
    event.set(cx, "targetId", id)?;
    if operation == "create" {
        let label = cx.argument::<JsValue>(3)?;
        event.set(cx, "targetLabel", label)?;
    }
    let plan = cx.empty_object();
    plan.set(cx, "event", event)?;
    plan.prop(cx, "path").set(path)?;
    Ok(plan)
}
