use crate::health;
use neon::prelude::*;

#[neon::export]
fn public_health<'a>(
    cx: &mut FunctionContext<'a>,
    up: bool,
    contact: bool,
    consent: bool,
    start: f64,
    now: f64,
) -> JsResult<'a, JsObject> {
    let health = health::public_health(up, contact, consent, start, now);
    let intake = cx.empty_object();
    intake.prop(cx, "contact").set(health.contact)?;
    intake.prop(cx, "consent").set(health.consent)?;
    let result = cx.empty_object();
    result.prop(cx, "status").set(health.status)?;
    result.prop(cx, "database").set(health.database)?;
    result
        .prop(cx, "httpStatus")
        .set(health.http_status as f64)?;
    result.prop(cx, "intake").set(intake)?;
    result.prop(cx, "uptime").set(health.uptime)?;
    Ok(result)
}

#[neon::export]
fn service_check<'a>(
    cx: &mut FunctionContext<'a>,
    ok: bool,
    start: f64,
    now: f64,
) -> JsResult<'a, JsObject> {
    let (status, latency) = health::service_check(ok, start, now);
    let check = cx.empty_object();
    check.prop(cx, "status").set(status)?;
    check.prop(cx, "latencyMs").set(latency)?;
    Ok(check)
}

#[neon::export]
fn runtime_stats<'a>(
    cx: &mut FunctionContext<'a>,
    rss: f64,
    used: f64,
    total: f64,
    uptime: f64,
) -> JsResult<'a, JsObject> {
    let ([rss, used, total], seconds) = health::runtime_stats(rss, used, total, uptime);
    let memory = cx.empty_object();
    memory.prop(cx, "rssmb").set(rss)?;
    memory.prop(cx, "heapUsedMb").set(used)?;
    memory.prop(cx, "heapTotalMb").set(total)?;
    let result = cx.empty_object();
    result.prop(cx, "memory").set(memory)?;
    result.prop(cx, "uptimeSec").set(seconds)?;
    Ok(result)
}

#[neon::export]
fn format_uptime(cx: &mut FunctionContext, seconds: f64) -> NeonResult<String> {
    health::format_uptime(seconds, |n| Ok(cx.number(n).to_string(cx)?.value(cx)))
}
