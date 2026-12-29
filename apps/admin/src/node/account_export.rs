use crate::account_export::{ADMIN_ROLE, actor_reference, audit_row};
use neon::prelude::*;

#[neon::export]
fn project_account_audit<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let as_target = cx.argument::<JsBoolean>(0)?.value(cx);
    let row = cx.argument::<JsObject>(1)?;
    let role = cx.string(ADMIN_ROLE).upcast::<JsValue>();
    let fields = audit_row(
        as_target,
        |key| {
            let value = row.get_value(cx, key)?;
            if key != "at" {
                return Ok(value);
            }
            let date = cx.global::<JsFunction>("Date")?.construct(cx, [value])?;
            super::iso(cx, date.upcast())
        },
        role,
    )?;
    super::export_row(cx, fields)
}

#[neon::export]
fn reduce_actors_to_role<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let spread = cx.argument::<JsFunction>(1)?;
    if !value.is_a::<JsObject, _>(cx) {
        return Ok(value);
    }
    let receiver = cx.undefined();
    let role = cx.string(ADMIN_ROLE);
    type Slot<'a> = (Handle<'a, JsObject>, Handle<'a, JsString>);
    let mut pending = vec![(None::<Slot>, value)];
    let mut result = value;
    while let Some((parent, source)) = pending.pop() {
        let copy = spread
            .call(cx, receiver, [source])?
            .downcast_or_throw::<JsObject, _>(cx)?;
        if let Some((object, key)) = parent {
            object.set(cx, key, copy)?;
        } else {
            result = copy.upcast();
        }
        let array = copy.is_a::<JsArray, _>(cx);
        let keys = copy.get_own_property_names(cx)?;
        for index in 0..keys.len(cx) {
            let key = keys.get::<JsString, _, _>(cx, index)?;
            if array && key.value(cx) == "length" {
                continue;
            }
            let child = copy.get_value(cx, key)?;
            if !array && actor_reference(&key.to_utf16(cx), child.is_a::<JsNull, _>(cx)) {
                copy.set(cx, key, role)?;
            } else if child.is_a::<JsObject, _>(cx) {
                pending.push((Some((copy, key)), child));
            }
        }
    }
    Ok(result)
}
