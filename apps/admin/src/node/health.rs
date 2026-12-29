use crate::{deadlines, health};
use neon::prelude::*;
use neon::types::JsDate;

fn intake<'a>(
    cx: &mut FunctionContext<'a>,
    health: &health::PublicHealth,
) -> JsResult<'a, JsObject> {
    let intake = cx.empty_object();
    intake.prop(cx, "contact").set(health.contact)?;
    intake.prop(cx, "consent").set(health.consent)?;
    Ok(intake)
}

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
    let intake = intake(cx, &health)?;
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
fn health_response<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let input = cx.argument::<JsObject>(0)?;
    let reason = input.get_value(cx, "reason")?;
    let health = health::public_health(
        reason.is_a::<JsNull, _>(cx),
        input.get::<JsBoolean, _, _>(cx, "contact")?.value(cx),
        input.get::<JsBoolean, _, _>(cx, "consent")?.value(cx),
        input.get::<JsNumber, _, _>(cx, "start")?.value(cx),
        input.get::<JsNumber, _, _>(cx, "now")?.value(cx),
    );
    let configured = intake(cx, &health)?;
    let body = cx.empty_object();
    body.prop(cx, "status").set(health.status)?;
    body.prop(cx, "database").set(health.database)?;
    if let Ok(reason) = reason.downcast::<JsObject, _>(cx) {
        let safe = cx.empty_object();
        for field in ["name", "code"] {
            let value = reason.get_value(cx, field)?;
            safe.set(cx, field, value)?;
        }
        body.set(cx, "reason", safe)?;
    }
    let reading = input.get::<JsDate, _, _>(cx, "timestamp")?.value(cx);
    let Some(timestamp) = deadlines::time_clip(reading).and_then(deadlines::iso_timestamp) else {
        return cx.throw_range_error("Invalid time value");
    };
    let env = input.get_value(cx, "env")?;
    let build = input.get_value(cx, "buildSha")?;
    let env = super::string(cx, env);
    let build = super::string(cx, build);
    let (env, build) = health::build_info(env.as_deref(), build.as_deref());
    body.set(cx, "intake", configured)?;
    body.prop(cx, "uptime").set(health.uptime)?;
    body.prop(cx, "timestamp").set(timestamp)?;
    body.prop(cx, "env").set(env)?;
    let sha: Handle<JsValue> = match build {
        Some(label) => cx.string(label).upcast(),
        None => cx.null().upcast(),
    };
    body.set(cx, "buildSha", sha)?;
    let headers = cx.empty_object();
    headers
        .prop(cx, "Cache-Control")
        .set(health::CACHE_CONTROL)?;
    let init = cx.empty_object();
    init.prop(cx, "status").set(f64::from(health.http_status))?;
    init.set(cx, "headers", headers)?;
    super::export_row(cx, vec![("body", body.upcast()), ("init", init.upcast())])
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
