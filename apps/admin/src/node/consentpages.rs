use crate::consentpages as page;
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::{Value, json};

#[neon::export]
fn consent_layout() -> Json<Value> {
    let states = crate::views::CONSENT_STATES
        .into_iter()
        .map(|(key, label, _)| (key.to_owned(), Value::from(label)))
        .collect::<serde_json::Map<_, _>>();
    Json(json!({
        "categories":page::CATEGORIES,
        "labels":{"analytics":page::LABELS[0],"marketing":page::LABELS[1]},
        "states":states,
        "register":page::REGISTER,
        "latestIndex":0,
        "accountPrefix":"/users/",
        "anonymous":"Anonymous subject",
        "unlinked":"Not linked to an account"
    }))
}

#[neon::export]
fn consent_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let search = cx.argument::<JsValue>(0)?;
    let cursor = cx.argument::<JsValue>(1)?;
    let normalize = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let raw = normalize.call(cx, receiver, [search])?;
    let trimmed = if let Ok(text) = raw.downcast::<JsString, _>(cx) {
        let (start, end) = page::search_bounds(&text.to_utf16(cx));
        let from = cx.number(start as f64);
        let to = cx.number(end as f64);
        cx.global::<JsFunction>("String")?
            .get::<JsObject, _, _>(cx, "prototype")?
            .get::<JsFunction, _, _>(cx, "slice")?
            .call(cx, text, [from.upcast::<JsValue>(), to.upcast()])?
            .downcast_or_throw::<JsString, _>(cx)?
    } else {
        cx.string("")
    };
    let query = if trimmed.size_utf16(cx) == 0 {
        cx.undefined().upcast()
    } else {
        trimmed.upcast()
    };
    let cursor = normalize.call(cx, receiver, [cursor])?;
    let params = super::export_row(cx, vec![("search", query), ("cursor", cursor)])?;
    super::export_row(
        cx,
        vec![("trimmed", trimmed.upcast()), ("params", params.upcast())],
    )
}

#[neon::export]
fn consent_next_prefix<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let trimmed = cx.argument::<JsString>(0)?;
    let encoded = if trimmed.size_utf16(cx) == 0 {
        String::new()
    } else {
        let receiver = cx.undefined();
        cx.global::<JsFunction>("encodeURIComponent")?
            .call(cx, receiver, [trimmed.upcast::<JsValue>()])?
            .downcast_or_throw::<JsString, _>(cx)?
            .value(cx)
    };
    Ok(cx.string(page::next_prefix(&encoded)))
}

#[neon::export]
fn consent_empty(size: f64, searching: bool) -> Json<Option<page::Empty>> {
    Json(page::empty(size, searching))
}

#[neon::export]
fn consent_truncate_at(size: f64, compact: bool) -> Json<Option<usize>> {
    Json(page::truncate_at(size, compact))
}

#[neon::export]
fn consent_initials(mask: String) -> Json<Vec<usize>> {
    Json(page::initials(&mask))
}

#[neon::export]
fn consent_event_suffix(size: f64) -> String {
    page::suffix(size).into()
}

#[neon::export]
fn consent_no_events(size: f64) -> bool {
    page::no_events(size)
}

#[neon::export]
fn consent_decision(granted: bool) -> String {
    page::decision(granted).into()
}

#[neon::export]
fn consent_date(ms: f64, seconds: bool) -> String {
    crate::deadlines::utc_label(ms, seconds)
}
