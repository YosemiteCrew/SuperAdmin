use super::property;
use crate::history::{self, Projection};
use neon::prelude::*;

fn get_time<'a>(cx: &mut FunctionContext<'a>, at: Handle<'a, JsValue>) -> JsResult<'a, JsValue> {
    let method = property(cx, at, "getTime")?;
    let Ok(method) = method.downcast::<JsFunction, _>(cx) else {
        return cx.throw_type_error("row.at.getTime is not a function");
    };
    method.call(cx, at, [])
}

fn project<'a>(cx: &mut FunctionContext<'a>, projection: Projection) -> JsResult<'a, JsObject> {
    let row = cx
        .argument_opt(0)
        .unwrap_or_else(|| cx.undefined().upcast());
    let fields = history::project(
        cx,
        projection,
        |cx, key| property(cx, row, key),
        |cx, label| {
            let receiver = cx.undefined();
            Ok(cx
                .global::<JsFunction>("Boolean")?
                .call(cx, receiver, [label])?
                .downcast_or_throw::<JsBoolean, _>(cx)?
                .value(cx))
        },
        get_time,
    )?;
    super::export_row(cx, fields)
}

#[neon::export]
fn history_from_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    project(cx, Projection::Stored)
}

#[neon::export]
fn history_to_public_event<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    project(cx, Projection::Public)
}
