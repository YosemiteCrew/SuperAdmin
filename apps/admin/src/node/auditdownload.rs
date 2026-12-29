use crate::auditdownload::{self, Cell, Filter};
use neon::prelude::*;

fn missing(cx: &mut FunctionContext, value: &Handle<JsValue>) -> bool {
    value.is_a::<JsUndefined, _>(cx) || value.is_a::<JsNull, _>(cx)
}

#[neon::export]
fn audit_download_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let inputs = cx.argument::<JsObject>(0)?;
    let action = cx.argument::<JsFunction>(1)?;
    let date = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let fields = auditdownload::query(|key, filter| {
        let value = inputs
            .get::<JsFunction, _, _>(cx, key)?
            .call(cx, receiver, [])?;
        match filter {
            Filter::Action => action.call(cx, receiver, [value]),
            Filter::Search => Ok(value),
            Filter::Date(boundary) => {
                let bound = cx.string(boundary);
                date.call(cx, receiver, [value, bound.upcast()])
            }
        }
    })?;
    super::export_row(cx, fields)
}

#[neon::export]
fn audit_download_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let read = cx.argument::<JsFunction>(0)?;
    let timestamp = cx.argument::<JsFunction>(1)?;
    let label = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let empty = cx.string("").upcast();
    let fields = auditdownload::row(
        cx,
        |cx, cell| match cell {
            Cell::Timestamp => timestamp.call(cx, receiver, []),
            Cell::ActionLabel => label.call(cx, receiver, []),
            Cell::Field(key) => {
                let name = cx.string(key);
                read.call(cx, receiver, [name.upcast()])
            }
        },
        missing,
        empty,
    )?;
    let row = JsArray::new(cx, fields.len());
    for (index, value) in fields.into_iter().enumerate() {
        row.set(cx, index as u32, value)?;
    }
    Ok(row)
}
