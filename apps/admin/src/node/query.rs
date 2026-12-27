use crate::query::Query;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

pub(super) fn present<'a>(
    cx: &mut FunctionContext<'a>,
    value: Handle<'a, JsValue>,
) -> NeonResult<bool> {
    let boolean = cx.global::<JsFunction>("Boolean")?;
    Ok(boolean
        .call(cx, boolean, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

pub(super) fn build<'a>(
    cx: &mut FunctionContext<'a>,
    query: Query<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    match query {
        Query::Input(value) => Ok(value),
        Query::Fixed(value) => Ok(Json(value).try_into_js(cx)?.upcast()),
        Query::List(items) => {
            let list = JsArray::new(cx, items.len());
            for (index, item) in items.into_iter().enumerate() {
                let value = build(cx, item)?;
                list.set(cx, index as u32, value)?;
            }
            Ok(list.upcast())
        }
        Query::Object(fields) => {
            let mut props = Vec::with_capacity(fields.len());
            for (key, value) in fields {
                props.push((key, build(cx, value)?));
            }
            Ok(super::export_row(cx, props)?.upcast())
        }
    }
}
