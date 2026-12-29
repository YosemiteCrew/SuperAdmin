use crate::campaign::{Campaign, Tally, workers};
use neon::prelude::*;
use neon::types::extract::Json;

impl Finalize for Campaign {}

#[neon::export]
fn start_campaign<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsBox<Campaign>> {
    Ok(cx.boxed(Campaign::default()))
}

#[neon::export]
fn campaign_workers(length: f64) -> f64 {
    workers(length) as f64
}

#[neon::export]
fn next_campaign_item<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let run = cx.argument::<JsBox<Campaign>>(0)?;
    let length = cx.argument::<JsNumber>(1)?.value(cx);
    let read = cx.argument::<JsFunction>(2)?;
    let item = run.next(length, |index| {
        let receiver = cx.undefined();
        let key = cx.number(index as f64);
        read.call(cx, receiver, [key.upcast()])
    })?;
    Ok(item.unwrap_or_else(|| cx.undefined().upcast()))
}

#[neon::export]
fn record_campaign_result(run: Handle<JsBox<Campaign>>, succeeded: bool) {
    run.record(succeeded);
}

#[neon::export]
fn campaign_tally(run: Handle<JsBox<Campaign>>) -> Json<Tally> {
    Json(run.tally())
}
