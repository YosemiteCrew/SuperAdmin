use crate::mailverification as mail;
use neon::{prelude::*, types::extract::Json};

#[neon::export]
fn mail_target(found: bool, verified: bool) -> Json<Option<mail::Action>> {
    Json(mail::target(found, verified))
}

#[neon::export]
fn mail_tenant_index(has_email: bool) -> Json<Option<usize>> {
    Json(mail::tenant_index(has_email))
}

#[neon::export]
fn mail_use_default(is_null: bool, is_undefined: bool) -> bool {
    mail::use_default(is_null, is_undefined)
}

#[neon::export]
fn mail_accepted(cx: &mut FunctionContext) -> NeonResult<bool> {
    let status = cx.argument::<JsValue>(0)?;
    Ok(mail::accepted(super::string(cx, status).as_deref()))
}

#[neon::export]
fn mail_after_check(verified: bool) -> Json<mail::AfterCheck> {
    Json(mail::after_check(verified))
}

#[neon::export]
fn mail_changed(cx: &mut FunctionContext) -> NeonResult<bool> {
    let array = cx.argument::<JsArray>(0)?;
    let mut results = Vec::with_capacity(array.len(cx) as usize);
    for i in 0..array.len(cx) {
        let value = array.get_value(cx, i)?;
        results.push(value.downcast::<JsBoolean, _>(cx).ok().map(|v| v.value(cx)));
    }
    Ok(mail::changed(&results))
}
