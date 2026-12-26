use crate::orgdetail;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn org_detail_plan(cx: &mut FunctionContext) -> NeonResult<Json<orgdetail::Plan>> {
    let demo = cx.argument::<JsValue>(0)?;
    let checks = cx.argument::<JsValue>(1)?;
    let environment = cx.argument::<JsString>(2)?.value(cx);
    Ok(Json(orgdetail::plan(
        &super::string(cx, demo).unwrap_or_default(),
        &super::string(cx, checks).unwrap_or_default(),
        &environment,
    )))
}

#[neon::export]
fn org_top_actions(entries: Json<Vec<(usize, usize)>>) -> Json<Vec<(usize, usize)>> {
    Json(orgdetail::top_actions(&entries.0))
}
