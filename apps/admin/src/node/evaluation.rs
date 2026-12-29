use super::number;
use crate::evaluation::{self, Source};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn organization_evaluation() -> Json<evaluation::Evaluation> {
    Json(evaluation::EVALUATION)
}

#[neon::export]
fn website_probability<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    Ok(match evaluation::website_probability(number(cx, value)) {
        Some(p) => cx.number(p).upcast(),
        None => cx.null().upcast(),
    })
}

#[neon::export]
fn map_probability_to_status(cx: &mut FunctionContext) -> NeonResult<&'static str> {
    let p = cx.argument::<JsValue>(0)?;
    let pass = cx.argument::<JsValue>(1)?;
    let warn = cx.argument::<JsValue>(2)?;
    evaluation::probability_status(number(cx, p), number(cx, pass), number(cx, warn), |index| {
        let compare = cx.argument::<JsFunction>(3)?;
        let threshold = [pass, warn][index];
        let this = cx.undefined();
        Ok(compare
            .call(cx, this, [threshold])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })
}

#[neon::export]
fn get_status_detail<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    match super::string(cx, value)
        .as_deref()
        .and_then(evaluation::status_detail)
    {
        Some(detail) => Ok(cx.string(detail).upcast()),
        None => Ok(cx.undefined().upcast()),
    }
}

#[neon::export]
fn build_plausibility_state<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let name = cx.argument::<JsValue>(0)?;
    let organization = cx.argument::<JsFunction>(1)?;
    let address = cx.argument::<JsFunction>(2)?;
    let this = cx.undefined();
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let fields = evaluation::plausibility_state(name, |source, key| {
        let read = match source {
            Source::Organization => organization,
            Source::Address => address,
        };
        let key = cx.string(key);
        let value = read.call(cx, this, [key.upcast()])?;
        let present = boolean
            .call(cx, this, [value])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx);
        Ok(present.then_some(value))
    })?;
    let entries = fields
        .into_iter()
        .map(|(key, value)| (key, value.unwrap_or_else(|| cx.null().upcast())))
        .collect();
    super::export_row(cx, entries)
}

#[neon::export]
fn parse_plausibility_answer<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let raw = cx.argument::<JsValue>(0)?;
    let levels = cx.argument::<JsArray>(1)?;
    let parsed = evaluation::parse_answer(number(cx, raw), levels.len(cx), |index| {
        let read = cx.argument::<JsFunction>(2)?;
        let this = cx.undefined();
        let values = read.call(cx, this, [])?;
        if values.is_a::<JsFunction, _>(cx) {
            return Ok(None);
        }
        let Ok(values) = values.downcast::<JsObject, _>(cx) else {
            return Ok(None);
        };
        let value = values.get_value(cx, index)?;
        Ok(number(cx, value))
    })?;
    let Some((index, probability)) = parsed else {
        return Ok(cx.null().upcast());
    };
    let level = levels.get_value(cx, index)?;
    let probability = cx.number(probability).upcast();
    let result = super::export_row(cx, vec![("level", level), ("probability", probability)])?;
    Ok(result.upcast())
}
