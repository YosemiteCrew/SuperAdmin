use crate::caseload::{self, Argument};
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

fn argument<'a>(
    cx: &mut FunctionContext<'a>,
    query: Argument<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    match query {
        Argument::Value(value) => Ok(value),
        Argument::Null => Ok(cx.null().upcast()),
        Argument::OpenStatuses => Json(caseload::OPEN).try_into_js(cx),
        Argument::Object(fields) => {
            let mut entries = Vec::with_capacity(fields.len());
            for (key, value) in fields {
                entries.push((key, argument(cx, value)?));
            }
            Ok(super::export_row(cx, entries)?.upcast())
        }
    }
}

#[neon::export]
fn caseload_create<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let email = cx.argument::<JsValue>(0)?;
    let kind = cx.argument::<JsValue>(1)?;
    let notes = cx.argument::<JsValue>(2)?;
    let this = cx.undefined();
    let present = cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [notes])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx);
    let received = cx.argument::<JsValue>(3)?;
    let due = cx.argument::<JsValue>(4)?;
    argument(
        cx,
        caseload::create(email, kind, present.then_some(notes), received, due),
    )
}

#[neon::export]
fn caseload_lookup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    argument(cx, caseload::lookup(id))
}

#[neon::export]
fn caseload_transition<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let requested = cx.argument::<JsValue>(0)?;
    let requested = super::string(cx, requested).unwrap_or_default();
    let now = cx.argument::<JsValue>(1)?;
    let input = cx.argument::<JsObject>(2)?;
    let query = caseload::transition(
        &requested,
        now,
        input.get_value(cx, "id")?,
        input.get_value(cx, "expectedStatus")?,
        input.get_value(cx, "status")?,
        input.get_value(cx, "handledBy")?,
    );
    argument(cx, query)
}

#[neon::export]
fn caseload_applied(count: f64) -> bool {
    caseload::applied(count)
}

#[neon::export]
fn caseload_conflict<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsValue>(0)?;
    let mut current = cx.null().upcast();
    if let Ok(row) = row.downcast::<JsObject, _>(cx) {
        let status = row.get_value(cx, "status")?;
        if super::string(cx, status).is_some_and(|s| caseload::known_status(&s)) {
            current = row.get_value(cx, "status")?;
        }
    }
    let ok = cx.boolean(false).upcast();
    super::export_row(cx, vec![("ok", ok), ("currentStatus", current)])
}

#[neon::export]
fn caseload_counts<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let now = cx.argument::<JsValue>(0)?;
    let queries = cx.empty_array();
    for (index, query) in caseload::counts(now).into_iter().enumerate() {
        let args = cx.empty_array();
        if let Some(query) = query {
            let value = argument(cx, query)?;
            args.set(cx, 0, value)?;
        }
        queries.set(cx, index as u32, args)?;
    }
    Ok(queries)
}
