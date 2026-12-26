use crate::orgactions;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn organization_id<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    if let Ok(id) = value.downcast::<JsString, _>(cx)
        && id.size_utf16(cx) != 0
    {
        return Ok(value);
    }
    Ok(cx.null().upcast())
}

#[neon::export]
fn organization_status_plan<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let intent = cx.argument::<JsString>(0)?.value(cx);
    let env = cx.argument::<JsString>(1)?.value(cx);
    let default = cx.argument::<JsString>(2)?.value(cx);
    let read = cx.argument::<JsFunction>(3)?;
    let plan = orgactions::status(&intent, &env, &default, |field| -> NeonResult<_> {
        let this = cx.undefined();
        let key = cx.string(field);
        let flag = read.call(cx, this, [key.upcast()])?;
        Ok(flag.downcast::<JsBoolean, _>(cx).ok().map(|v| v.value(cx)))
    })?;
    let Some(plan) = plan else {
        return cx.throw_type_error("Unknown organization action");
    };
    Ok(Json(plan).try_into_js(cx)?.upcast())
}

fn units(cx: &mut FunctionContext, value: Handle<JsValue>) -> Vec<u16> {
    value
        .downcast::<JsString, _>(cx)
        .map(|s| s.to_utf16(cx))
        .unwrap_or_default()
}

#[neon::export]
fn prepare_organization_note<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let org = cx.argument::<JsValue>(0)?;
    let content = cx.argument::<JsValue>(1)?;
    let max = cx.argument::<JsNumber>(2)?.value(cx) as usize;
    let result = cx.empty_object();
    if let Err(error) = orgactions::validate_note(&units(cx, org), &units(cx, content), max) {
        result.prop(cx, "error").set(error)?;
    } else {
        result.set(cx, "orgId", org)?;
        result.set(cx, "content", content)?;
        result.prop(cx, "action").set(orgactions::NOTE)?;
        result.prop(cx, "targetType").set(orgactions::TARGET)?;
        result.prop(cx, "detail").set(orgactions::DETAIL)?;
    }
    Ok(result)
}
