use crate::publishing::{self, Field, Response};
use neon::prelude::*;

fn outcome_source<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let value = cx.argument::<JsValue>(0)?;
    if let Ok(source) = value.downcast::<JsObject, _>(cx) {
        return Ok(source);
    }
    cx.global::<JsFunction>("Object")?.construct(cx, [value])
}

fn response<'cx>(
    cx: &mut FunctionContext<'cx>,
    source: Handle<'cx, JsObject>,
    mapping: Response,
) -> JsResult<'cx, JsObject> {
    let mut fields = Vec::with_capacity(mapping.fields.len());
    for &(key, ref field) in mapping.fields {
        let value = match field {
            Field::Text(text) => cx.string(text).upcast(),
            Field::Bool(flag) => cx.boolean(*flag).upcast(),
            Field::Input(name) => source.get_value(cx, *name)?,
        };
        fields.push((key, value));
    }
    let body = super::export_row(cx, fields)?;
    let status = cx.number(mapping.status);
    super::export_row(
        cx,
        vec![("status", status.upcast()), ("body", body.upcast())],
    )
}

#[neon::export]
fn publish_outcome<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    let source = outcome_source(cx)?;
    let ok = cx.argument::<JsBoolean>(1)?.value(cx);
    let reason = if ok {
        None
    } else {
        let value = source.get_value(cx, "reason")?;
        super::string(cx, value)
    };
    response(
        cx,
        source,
        publishing::outcome(ok, reason.as_deref().unwrap_or_default()),
    )
}

#[neon::export]
fn instagram_publish_outcome<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    let source = outcome_source(cx)?;
    let ok = cx.argument::<JsBoolean>(1)?.value(cx);
    let key = if ok { "state" } else { "reason" };
    let mapping = publishing::instagram_outcome(ok, || {
        let value = source.get_value(cx, key)?;
        NeonResult::Ok(super::string(cx, value).unwrap_or_default())
    })?;
    response(cx, source, mapping)
}

#[neon::export]
fn publish_failure<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    let error = cx.argument::<JsValue>(0)?.downcast::<JsObject, _>(cx).ok();
    let mapping = publishing::failure(error.is_some());
    let source = error.unwrap_or_else(|| cx.empty_object());
    response(cx, source, mapping)
}
