use super::{export_row, number};
use crate::statistics::{self, Settings};
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};

#[neon::export]
fn create_statistics_cache<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let store = Rc::new(RefCell::new(
        statistics::cache::Cache::<Root<JsObject>>::new(),
    ));
    let reader = store.clone();
    let writer = store.clone();
    let get = JsFunction::new(cx, move |mut cx| {
        let now = cx.argument::<JsNumber>(0)?.value(&mut cx);
        Ok(match reader.borrow().get(now) {
            Some(entry) => entry.to_inner(&mut cx).upcast::<JsValue>(),
            None => cx.null().upcast(),
        })
    })?;
    let put = JsFunction::new(cx, move |mut cx| {
        let now = cx.argument::<JsNumber>(0)?.value(&mut cx);
        let entry = cx.argument::<JsObject>(1)?.root(&mut cx);
        if let Some(old) = writer.borrow_mut().put(now, entry) {
            old.drop(&mut cx);
        }
        Ok(cx.undefined())
    })?;
    let clear = JsFunction::new(cx, move |mut cx| {
        if let Some(old) = store.borrow_mut().clear() {
            old.drop(&mut cx);
        }
        Ok(cx.undefined())
    })?;
    let methods = cx.empty_object();
    methods.prop(cx, "get").set(get)?;
    methods.prop(cx, "put").set(put)?;
    methods.prop(cx, "clear").set(clear)?;
    Ok(methods)
}

#[neon::export]
fn statistics_expired(age_ms: f64) -> bool {
    statistics::expired(age_ms)
}

#[neon::export]
fn statistics_signup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let total = cx.argument::<JsValue>(0)?;
    let latest = cx.argument::<JsValue>(1)?;
    let this = cx.undefined();
    let present = match number(cx, latest) {
        Some(millis) => statistics::has_timestamp(millis),
        None => cx
            .global::<JsFunction>("Boolean")?
            .call(cx, this, [latest])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx),
    };
    let fields = statistics::signup(total, present, cx.null().upcast(), || {
        cx.argument::<JsFunction>(2)?.call(cx, this, [latest])
    })?;
    export_row(cx, fields)
}

#[neon::export]
fn statistics_success() -> Json<Settings> {
    Json(statistics::success())
}

#[neon::export]
fn statistics_unavailable() -> Json<(Value, Settings)> {
    Json(statistics::unavailable())
}
