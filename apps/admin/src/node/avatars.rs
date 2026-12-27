use crate::avatars;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn admin_avatar(cx: &mut FunctionContext) -> NeonResult<Json<(u8, Vec<u16>)>> {
    let name = cx.argument::<JsString>(0)?.to_utf16(cx);
    let email = cx.argument::<JsString>(1)?.to_utf16(cx);
    Ok(Json((
        avatars::tone(&email),
        avatars::admin_initials(&name, &email),
    )))
}

#[neon::export]
fn user_avatar(cx: &mut FunctionContext) -> NeonResult<Json<(u8, Vec<u16>)>> {
    let id = cx.argument::<JsString>(0)?.to_utf16(cx);
    let email = cx.argument::<JsString>(1)?.to_utf16(cx);
    Ok(Json((avatars::tone(&id), avatars::user_initials(&email))))
}
