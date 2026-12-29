use crate::authroute::{self, Window};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn rate_window<'a>(
    cx: &mut FunctionContext<'a>,
    now: f64,
    oldest: f64,
    start: Option<f64>,
    count: Option<f64>,
) -> JsResult<'a, JsObject> {
    let previous = start
        .zip(count)
        .map(|(start, count)| Window { start, count });
    let decision = authroute::check(now, previous, oldest);
    let output = cx.empty_object();
    output.prop(cx, "windowStart").set(decision.window.start)?;
    output.prop(cx, "count").set(decision.window.count)?;
    output.prop(cx, "allowed").set(decision.allowed)?;
    output.prop(cx, "remaining").set(decision.remaining)?;
    output.prop(cx, "resetMs").set(decision.reset_ms)?;
    output.prop(cx, "sweepMs").set(decision.sweep_ms)?;
    Ok(output)
}

#[neon::export]
fn rate_rejection<'a>(
    cx: &mut FunctionContext<'a>,
    auth: bool,
    reset_ms: f64,
    now: f64,
) -> JsResult<'a, JsObject> {
    let plan = authroute::rejection(auth, reset_ms, now);
    let output = cx.empty_object();
    output.prop(cx, "body").set(Json(plan.body))?;
    output.prop(cx, "status").set(plan.status)?;
    output.prop(cx, "retrySeconds").set(plan.retry_seconds)?;
    Ok(output)
}

#[neon::export]
fn auth_cache_fallback(present: bool) -> Json<Option<&'static str>> {
    Json(authroute::cache_fallback(present))
}

#[neon::export]
fn auth_expirations(pathname: String) -> Json<Option<[String; 5]>> {
    Json(authroute::expirations(&pathname))
}
