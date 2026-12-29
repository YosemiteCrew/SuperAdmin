use crate::consentwrite::{self, Field, Write};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn consent_writes(user_id: bool, email: bool) -> Json<Vec<Write>> {
    Json(consentwrite::writes(user_id, email))
}

fn resolve<'a>(
    cx: &mut FunctionContext<'a>,
    values: Handle<'a, JsObject>,
    field: Field,
) -> JsResult<'a, JsValue> {
    match field {
        Field::Value(name) => values.get_value(cx, name),
        Field::Nullable(name) => {
            let value = values.get_value(cx, name)?;
            if value.is_a::<JsUndefined, _>(cx) {
                Ok(cx.null().upcast())
            } else {
                Ok(value)
            }
        }
        Field::Null => Ok(cx.null().upcast()),
        Field::Object(fields) => {
            let mut row = Vec::with_capacity(fields.len());
            for (key, item) in fields {
                row.push((key, resolve(cx, values, item)?));
            }
            Ok(super::export_row(cx, row)?.upcast())
        }
        Field::List(fields) => {
            let list = JsArray::new(cx, fields.len());
            for (i, item) in fields.into_iter().enumerate() {
                let value = resolve(cx, values, item)?;
                list.set(cx, i as u32, value)?;
            }
            Ok(list.upcast())
        }
    }
}

#[neon::export]
fn consent_activity<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let values = cx.argument::<JsObject>(0)?;
    resolve(cx, values, consentwrite::activity())
}

#[neon::export]
fn consent_fill<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let values = cx.argument::<JsObject>(0)?;
    let user_id = cx.argument::<JsBoolean>(1)?.value(cx);
    let email = cx.argument::<JsBoolean>(2)?.value(cx);
    resolve(cx, values, consentwrite::fill(user_id, email))
}

#[neon::export]
fn consent_event_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let values = cx.argument::<JsObject>(0)?;
    resolve(cx, values, consentwrite::event())
}
