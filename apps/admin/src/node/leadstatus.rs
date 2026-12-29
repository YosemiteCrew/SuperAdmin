use crate::leadstatus::{self, Change};
use neon::prelude::*;

#[neon::export]
fn contact_status_plan<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let change = Change {
        id: cx.argument::<JsValue>(0)?,
        status: cx.argument::<JsValue>(1)?,
        expected: cx.argument::<JsValue>(2)?,
        actor: cx.argument::<JsValue>(3)?,
    };
    let has_id = change
        .id
        .downcast::<JsString, _>(cx)
        .is_ok_and(|s| s.size_utf16(cx) > 0);
    let known = cx.argument::<JsFunction>(4)?;
    let receiver = cx.undefined();
    let error = change.validate(has_id, |value| -> NeonResult<bool> {
        Ok(known
            .call(cx, receiver, [value])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })?;
    let plan = cx.empty_object();
    if let Some(message) = error {
        plan.prop(cx, "error").set(message)?;
        return Ok(plan);
    }
    let input = cx.empty_object();
    input.set(cx, "requestId", change.id)?;
    input.set(cx, "status", change.status)?;
    input.set(cx, "expectedStatus", change.expected)?;
    input.set(cx, "actorId", change.actor)?;
    let event = cx.empty_object();
    let action = cx.string("contact.status_change").upcast();
    let kind = cx.string("contact_request").upcast();
    for (name, value) in change.event(action, kind) {
        event.set(cx, name, value)?;
    }
    plan.set(cx, "input", input)?;
    plan.set(cx, "audit", event)?;
    plan.prop(cx, "path").set(leadstatus::PATH)?;
    plan.prop(cx, "conflict").set(leadstatus::CONFLICT)?;
    Ok(plan)
}

#[neon::export]
fn contact_status_write<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let input = cx.argument::<JsObject>(0)?;
    let change = Change {
        id: input.get_value(cx, "requestId")?,
        expected: input.get_value(cx, "expectedStatus")?,
        status: input.get_value(cx, "status")?,
        actor: input.get_value(cx, "actorId")?,
    };
    let conditions = cx.empty_object();
    for (name, value) in change.conditions() {
        let clause = cx.empty_object();
        clause.set(cx, "equals", value)?;
        conditions.set(cx, name, clause)?;
    }
    let data = cx.empty_object();
    for (name, value) in change.updates() {
        data.set(cx, name, value)?;
    }
    let query = cx.empty_object();
    query.set(cx, "where", conditions)?;
    query.set(cx, "data", data)?;
    Ok(query)
}

#[neon::export]
fn contact_status_applied(count: f64) -> bool {
    leadstatus::applied(count)
}
