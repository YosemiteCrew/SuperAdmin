use crate::profile;
use neon::prelude::*;
use neon::types::extract::Json;

fn units(cx: &mut FunctionContext, index: usize) -> Option<Vec<u16>> {
    let value = cx.argument_opt(index)?.downcast::<JsString, _>(cx).ok()?;
    Some(value.to_utf16(cx))
}

fn js_name<'a>(cx: &mut FunctionContext<'a>, units: &[u16]) -> JsResult<'a, JsString> {
    if let Ok(value) = String::from_utf16(units) {
        return Ok(cx.string(value));
    }
    let string = cx.global::<JsFunction>("String")?;
    let args: Vec<Handle<JsValue>> = units.iter().map(|&u| cx.number(u).upcast()).collect();
    string
        .get::<JsFunction, _, _>(cx, "fromCharCode")?
        .call(cx, string, args)?
        .downcast_or_throw(cx)
}

#[neon::export]
fn profile_names<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let first = units(cx, 0);
    let last = units(cx, 1);
    let Some((first, last)) = profile::names(first.as_deref(), last.as_deref()) else {
        return Ok(cx.null().upcast());
    };
    let first = js_name(cx, first)?;
    let last = js_name(cx, last)?;
    let array = cx.global::<JsFunction>("Array")?;
    array
        .get::<JsFunction, _, _>(cx, "of")?
        .call(cx, array, [first.upcast(), last.upcast()])
}

#[neon::export]
fn profile_input(parsed: bool, has_names: bool) -> Json<profile::Decision> {
    Json(profile::input(parsed, has_names))
}

#[neon::export]
fn profile_session(failed: bool, present: bool, panel: bool) -> Json<profile::Decision> {
    Json(profile::session(failed, present, panel))
}
