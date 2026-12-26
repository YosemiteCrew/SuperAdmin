use crate::auditviews::{self, Banner, Row};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn audit_view_banner(cx: &mut FunctionContext) -> NeonResult<Json<Option<Banner>>> {
    let read = cx.argument::<JsFunction>(0)?;
    let this = cx.undefined();
    auditviews::banner(|fact| {
        let key = cx.string(fact);
        Ok(read
            .call(cx, this, [key.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })
    .map(Json)
}

#[neon::export]
fn audit_view_reasons() -> Json<([(&'static str, &'static str); 2], &'static str)> {
    Json((auditviews::REASONS, auditviews::MISSING))
}

#[neon::export]
fn audit_view_wording(partial: bool, singular: bool) -> &'static str {
    auditviews::wording(partial, singular)
}

#[neon::export]
fn audit_view_empty(timeline: bool, size: f64) -> Option<&'static str> {
    auditviews::empty(timeline, size)
}

#[neon::export]
fn audit_view_row(level: Option<String>, timeline: bool, show_target: bool) -> Json<Row> {
    Json(auditviews::row(level.as_deref(), timeline, show_target))
}
