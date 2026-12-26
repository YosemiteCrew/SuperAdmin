use crate::connections::{self, Provider};
use neon::prelude::*;
use neon::types::extract::Json;

fn provider(cx: &mut FunctionContext, name: &str) -> NeonResult<Provider> {
    match name {
        "instagram" => Ok(Provider::Instagram),
        "tiktok" => Ok(Provider::TikTok),
        _ => cx.throw_type_error("Unknown social provider"),
    }
}

#[neon::export]
fn connection_start(
    cx: &mut FunctionContext,
    name: String,
    same_origin: bool,
) -> NeonResult<Json<connections::Start>> {
    Ok(Json(provider(cx, &name)?.start(same_origin)))
}

#[neon::export]
fn connection_completion(
    cx: &mut FunctionContext,
    name: String,
) -> NeonResult<Json<connections::Completion>> {
    Ok(Json(provider(cx, &name)?.completion()))
}

#[neon::export]
fn connection_query(code_present: bool, state_present: bool) -> Json<Option<&'static str>> {
    Json(connections::query(code_present, state_present))
}

#[neon::export]
fn connection_lifetime(seconds: f64) -> Json<Option<&'static str>> {
    Json(connections::lifetime(seconds))
}

#[neon::export]
fn connection_expiry(now: f64, seconds: f64) -> f64 {
    connections::expiry(now, seconds)
}
