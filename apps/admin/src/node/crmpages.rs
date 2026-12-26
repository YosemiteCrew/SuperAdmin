use crate::crmpages;
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::Value;

#[neon::export]
fn crm_overview(plunk: bool, discord: bool) -> Json<crmpages::Overview> {
    Json(crmpages::overview(plunk, discord))
}

#[neon::export]
fn crm_show_failures(count: f64) -> bool {
    crmpages::show_failures(count)
}

#[neon::export]
fn crm_queue(cx: &mut FunctionContext) -> NeonResult<Json<Value>> {
    let statuses = cx.argument::<JsArray>(0)?;
    let keys = (0..statuses.len(cx))
        .map(|i| Ok(statuses.get::<JsString, _, _>(cx, i)?.value(cx)))
        .collect::<NeonResult<Vec<_>>>()?;
    let raw = cx.argument::<JsValue>(1)?;
    let input = super::string(cx, raw);
    Ok(Json(serde_json::json!(crmpages::queue(
        &keys,
        input.as_deref()
    ))))
}

#[neon::export]
fn crm_initials(mask: String) -> Json<Vec<usize>> {
    Json(crmpages::initials(&mask))
}

#[neon::export]
fn crm_card(cx: &mut FunctionContext) -> NeonResult<Json<crmpages::Card>> {
    let points = cx.argument::<JsArray>(0)?;
    let colors = cx.argument::<JsNumber>(1)?.value(cx) as u32;
    let codes = (0..points.len(cx))
        .map(|i| Ok(points.get::<JsNumber, _, _>(cx, i)?.value(cx) as u32))
        .collect::<NeonResult<Vec<_>>>()?;
    Ok(Json(crmpages::card(&codes, colors)))
}

#[neon::export]
fn crm_empty(list: String, size: f64) -> Json<Option<&'static str>> {
    Json(crmpages::empty_message(&list, size))
}
