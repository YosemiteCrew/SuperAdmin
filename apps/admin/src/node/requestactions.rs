use crate::requestactions::{self as actions, Write};
use neon::prelude::*;

fn field<'a>(cx: &mut FunctionContext<'a>, key: &str) -> JsResult<'a, JsValue> {
    let get = cx.argument::<JsFunction>(0)?;
    let receiver = cx.undefined();
    let name = cx.string(key);
    get.call(cx, receiver, [name.upcast()])
}

fn choices(cx: &mut FunctionContext, index: usize) -> NeonResult<Vec<String>> {
    cx.argument::<JsArray>(index)?
        .to_vec(cx)?
        .into_iter()
        .map(|item| Ok(item.downcast_or_throw::<JsString, _>(cx)?.value(cx)))
        .collect()
}

fn failure<'a>(cx: &mut FunctionContext<'a>, error: &str) -> JsResult<'a, JsObject> {
    let result = cx.empty_object();
    result.prop(cx, "ok").set(false)?;
    result.prop(cx, "error").set(error)?;
    Ok(result)
}

fn received_on<'a>(cx: &mut FunctionContext<'a>) -> NeonResult<Option<Handle<'a, JsObject>>> {
    let value = field(cx, "receivedOn")?;
    let Some(day) = super::string(cx, value) else {
        return Ok(None);
    };
    let Some(iso) = actions::midnight(&day) else {
        return Ok(None);
    };
    let date = cx.argument::<JsFunction>(1)?;
    let input = cx.string(iso);
    let received = date.construct(cx, [input.upcast()])?;
    let time = received
        .get::<JsFunction, _, _>(cx, "getTime")?
        .call(cx, received, [])?
        .downcast_or_throw::<JsNumber, _>(cx)?
        .value(cx);
    if time.is_nan() {
        return Ok(None);
    }
    let actual = super::iso(cx, received.upcast())?
        .downcast_or_throw::<JsString, _>(cx)?
        .value(cx);
    let valid = actions::accepted_day(&day, &actual, time, || -> NeonResult<f64> {
        let now = date.construct(cx, [])?;
        let set = now.get::<JsFunction, _, _>(cx, "setUTCHours")?;
        let hour = cx.number(24).upcast();
        let zero = cx.number(0).upcast();
        Ok(set
            .call(cx, now, [hour, zero, zero, zero])?
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx))
    })?;
    Ok(valid.then_some(received))
}

#[neon::export]
fn prepare_request_creation<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let email = field(cx, "subjectEmail")?;
    let kind = field(cx, "type")?;
    let notes = field(cx, "notes")?;
    let received = received_on(cx)?;
    let validate = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let valid = email.is_a::<JsString, _>(cx)
        && validate
            .call(cx, receiver, [email])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx);
    let types = choices(cx, 3)?;
    let date =
        match actions::validate_create(valid, super::string(cx, kind).as_deref(), &types, received)
        {
            Ok(date) => date,
            Err(message) => return failure(cx, &message),
        };
    let trim = cx.argument::<JsFunction>(4)?;
    let address = trim.call(cx, receiver, [email])?;
    let input = cx.empty_object();
    input.set(cx, "subjectEmail", address)?;
    input.set(cx, "type", kind)?;
    let notes = if notes.is_a::<JsString, _>(cx) {
        notes
    } else {
        receiver.upcast()
    };
    input.set(cx, "notes", notes)?;
    input.set(cx, "receivedAt", date)?;
    let result = cx.empty_object();
    result.prop(cx, "ok").set(true)?;
    result.set(cx, "input", input)?;
    Ok(result)
}

#[neon::export]
fn prepare_request_update<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let id = field(cx, "id")?;
    let status = field(cx, "status")?;
    let expected = field(cx, "expectedStatus")?;
    let actor = cx.argument::<JsValue>(1)?;
    let statuses = choices(cx, 2)?;
    let has_id = id
        .downcast::<JsString, _>(cx)
        .is_ok_and(|id| id.size_utf16(cx) > 0);
    if let Err(message) = actions::validate_update(
        has_id,
        super::string(cx, status).as_deref(),
        super::string(cx, expected).as_deref(),
        &statuses,
    ) {
        return failure(cx, message);
    }
    let input = cx.empty_object();
    input.set(cx, "id", id)?;
    input.set(cx, "status", status)?;
    input.set(cx, "expectedStatus", expected)?;
    input.set(cx, "handledBy", actor)?;
    let result = cx.empty_object();
    result.prop(cx, "ok").set(true)?;
    result.set(cx, "input", input)?;
    Ok(result)
}

#[neon::export]
fn finish_request_write<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let write = match cx.argument::<JsString>(0)?.value(cx).as_str() {
        "create" => Write::Created,
        "update" if cx.argument::<JsBoolean>(1)?.value(cx) => Write::Updated,
        "update" => Write::Stale,
        _ => return cx.throw_type_error("Unknown request operation"),
    };
    let plan = cx.empty_object();
    plan.prop(cx, "path").set(actions::PATH)?;
    let result = match write.audit_action() {
        Ok(action) => {
            let actor = cx.argument::<JsValue>(2)?;
            let id = cx.argument::<JsValue>(3)?;
            let label = cx.argument::<JsValue>(4)?;
            let audit = cx.empty_object();
            audit.prop(cx, "action").set(action)?;
            audit.set(cx, "actorId", actor)?;
            audit.prop(cx, "targetType").set(actions::TARGET)?;
            audit.set(cx, "targetId", id)?;
            audit.set(cx, "targetLabel", label)?;
            plan.set(cx, "audit", audit)?;
            let success = cx.empty_object();
            success.prop(cx, "ok").set(true)?;
            success
        }
        Err(message) => failure(cx, message)?,
    };
    plan.set(cx, "result", result)?;
    Ok(plan)
}
