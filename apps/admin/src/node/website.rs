use crate::{corroboration::Check, website};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn website_text<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsBuffer> {
    let html = cx.argument::<JsString>(0)?.to_utf16(cx);
    JsBuffer::from_slice(cx, &website::visible_text(&html))
}

#[neon::export]
fn website_fallback(cx: &mut FunctionContext) -> NeonResult<Json<Check>> {
    let name = cx.argument::<JsString>(0)?.to_utf16(cx);
    let text = cx.argument::<JsString>(1)?.to_utf16(cx);
    Ok(Json(website::fallback(&name, &text)))
}
