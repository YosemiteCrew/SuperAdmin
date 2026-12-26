use crate::subject::{Field, Projection};
use neon::prelude::*;

fn project<'a>(cx: &mut FunctionContext<'a>, projection: Projection) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsObject>(0)?;
    let mut fields = Vec::with_capacity(projection.fields().len());
    for &field in projection.fields() {
        let (key, value) = match field {
            Field::Value(key) => (key, row.get_value(cx, key)?),
            Field::Date(source, key) => {
                let value = row.get_value(cx, source)?;
                (key, super::iso(cx, value)?)
            }
            Field::NullableDate(key) => {
                let value = row.get_value(cx, key)?;
                (
                    key,
                    if value.is_a::<JsNull, _>(cx) {
                        value
                    } else {
                        super::iso(cx, value)?
                    },
                )
            }
            Field::Rows(key, child) => {
                let rows = row.get::<JsObject, _, _>(cx, key)?;
                let map = rows.get::<JsFunction, _, _>(cx, "map")?;
                let callback = JsFunction::new(cx, move |mut cx| project(&mut cx, child))?;
                (key, map.call(cx, rows, [callback.upcast()])?)
            }
        };
        fields.push((key, value));
    }
    super::export_row(cx, fields)
}

#[neon::export]
fn project_subject_lead<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    project(cx, Projection::Lead)
}

#[neon::export]
fn project_subject_consent<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    project(cx, Projection::Consent)
}

#[neon::export]
fn project_subject_request<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    project(cx, Projection::DataRequest)
}
