use crate::systemstatus::{self, Field, Users};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn latest_submission_query() -> Json<systemstatus::Latest> {
    Json(systemstatus::latest())
}

fn project<'a>(
    cx: &mut FunctionContext<'a>,
    samples: Handle<'a, JsObject>,
    field: Field,
) -> JsResult<'a, JsValue> {
    match field {
        Field::Sample(name) => samples.get_value(cx, name),
        Field::Default(name, fallback) => {
            let value = samples.get_value(cx, name)?;
            if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
                Ok(cx.string(fallback).upcast())
            } else {
                Ok(value)
            }
        }
        Field::Text(text) => Ok(cx.string(text).upcast()),
        Field::Zero => Ok(cx.number(0).upcast()),
        Field::Group(fields) => {
            let mut entries = Vec::with_capacity(fields.len());
            for (key, item) in fields {
                entries.push((key, project(cx, samples, item)?));
            }
            Ok(super::export_row(cx, entries)?.upcast())
        }
    }
}

#[neon::export]
fn system_report<'a>(
    cx: &mut FunctionContext<'a>,
    users: Json<Users>,
    roles_available: bool,
    intake_available: bool,
    samples: Handle<'a, JsObject>,
) -> JsResult<'a, JsValue> {
    project(
        cx,
        samples,
        systemstatus::report(users.0, roles_available, intake_available),
    )
}
