use super::{export_row, number};
use crate::clips::{self, Field};
use neon::prelude::*;

#[neon::export]
fn clips_upload_body<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let values = cx.argument::<JsValue>(0)?;
    let options = if values.is_a::<JsNull, _>(cx) {
        None
    } else {
        let options = values.downcast_or_throw::<JsArray, _>(cx)?;
        Some([
            options.get_value(cx, 0)?,
            options.get_value(cx, 1)?,
            options.get_value(cx, 2)?,
            options.get_value(cx, 3)?,
            options.get_value(cx, 4)?,
            options.get_value(cx, 5)?,
        ])
    };
    let sizes = [cx.argument(1)?, cx.argument(2)?];
    let source = cx.string(clips::SOURCE).upcast();
    let count = cx.number(clips::CHUNKS).upcast();
    clips::upload_body(options, sizes, source, count, |fields| {
        Ok(export_row(cx, fields)?.upcast())
    })
}

#[neon::export]
fn clips_content_range(cx: &mut FunctionContext, size: f64) -> NeonResult<String> {
    clips::content_range(size, |n| Ok(cx.number(n).to_string(cx)?.value(cx)))
}

fn read<'a>(
    cx: &mut FunctionContext<'a>,
    field: Field<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    let data = cx.argument::<JsObject>(0)?;
    match field {
        Field::Text(name) => {
            let value = data.get_value(cx, name)?;
            Ok(if value.is_a::<JsString, _>(cx) {
                value
            } else {
                cx.string("").upcast()
            })
        }
        Field::Flag(name) => {
            let enabled = data
                .get_value(cx, name)?
                .downcast::<JsBoolean, _>(cx)
                .is_ok_and(|v| v.value(cx));
            Ok(cx.boolean(enabled).upcast())
        }
        Field::Seconds(name) => {
            let value = data.get_value(cx, name)?;
            let seconds = clips::seconds(number(cx, value));
            Ok(cx.number(seconds).upcast())
        }
        Field::Raw(name) => data.get_value(cx, name),
        Field::Options(name) => {
            let array = cx.global::<JsFunction>("Array")?;
            let check = array.get::<JsFunction, _, _>(cx, "isArray")?;
            let options = data.get_value(cx, name)?;
            if check
                .call(cx, array, [options])?
                .downcast_or_throw::<JsBoolean, _>(cx)?
                .value(cx)
            {
                data.get_value(cx, name)
            } else {
                Ok(cx.empty_array().upcast())
            }
        }
        Field::Privacy(values) | Field::PostIds(values) => {
            let filter = cx.argument::<JsFunction>(1)?;
            let this = cx.undefined();
            filter.call(cx, this, [values])
        }
    }
}

#[neon::export]
fn clips_creator_info<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let fields = clips::creator(|field| read(cx, field))?;
    export_row(cx, fields)
}

#[neon::export]
fn clips_upload_target<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let fields = clips::target(|field| read(cx, field))?;
    export_row(cx, fields)
}

#[neon::export]
fn clips_publish_status<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let fields = clips::status(|field| read(cx, field))?;
    export_row(cx, fields)
}
