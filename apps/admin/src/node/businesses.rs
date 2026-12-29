use crate::businesses::{Operation, Response, load_message};
use neon::prelude::*;

#[neon::export]
fn business_request<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let operation = match cx.argument::<JsString>(0)?.value(cx).as_str() {
        "list" => Operation::List,
        "detail" => Operation::Detail,
        "members" => Operation::Members,
        "update" => Operation::Update,
        _ => return cx.throw_type_error("Unknown business operation"),
    };
    let request = operation.request(|| -> NeonResult<String> {
        let id = cx.argument::<JsValue>(1)?;
        let encode = cx.global::<JsFunction>("encodeURIComponent")?;
        let receiver = cx.undefined();
        Ok(encode
            .call(cx, receiver, [id])?
            .downcast_or_throw::<JsString, _>(cx)?
            .value(cx))
    })?;
    let plan = cx.empty_object();
    plan.prop(cx, "path").set(request.path)?;
    match request.response {
        Response::Ignore => {
            plan.prop(cx, "method").set("patch")?;
        }
        Response::Record(field) | Response::Collection(field) => {
            plan.prop(cx, "method").set("get")?;
            plan.prop(cx, "field").set(field)?;
            plan.prop(cx, "copyConfig").set(request.copy_config)?;
            plan.prop(cx, "emptyList")
                .set(matches!(request.response, Response::Collection(_)))?;
        }
    }
    Ok(plan)
}

#[neon::export]
fn business_load_config<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let cookie = cx.argument::<JsValue>(0)?;
    let base = cx.argument::<JsValue>(1)?;
    let headers = cx.empty_object();
    let cookie = if cookie.is_a::<JsNull, _>(cx) || cookie.is_a::<JsUndefined, _>(cx) {
        cx.string("").upcast()
    } else {
        cookie
    };
    headers.set(cx, "cookie", cookie)?;
    let config = cx.empty_object();
    config.set(cx, "headers", headers)?;
    config.set(cx, "baseUrl", base)?;
    Ok(config)
}

#[neon::export]
fn business_load_result<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let failed = cx.argument::<JsBoolean>(0)?.value(cx);
    let value = cx.argument::<JsValue>(1)?;
    let result = cx.empty_object();
    let organizations = if failed {
        cx.empty_array().upcast()
    } else {
        value
    };
    result.set(cx, "organizations", organizations)?;
    result.prop(cx, "loadError").set(failed)?;
    if failed {
        result.set(cx, "loadErrorDetail", value)?;
    }
    Ok(result)
}

#[neon::export]
fn business_load_message<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let mut text_arg = |index| -> NeonResult<Option<Handle<'a, JsValue>>> {
        let Some(value) = cx.argument_opt(index) else {
            return Ok(None);
        };
        let receiver = cx.undefined();
        let present = boolean
            .call(cx, receiver, [value])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx);
        Ok(present.then_some(value))
    };
    let base = text_arg(0)?;
    let detail = text_arg(2)?;
    let production = cx
        .argument_opt(1)
        .and_then(|env| env.downcast::<JsString, _>(cx).ok())
        .is_some_and(|env| env.value(cx) == "production");
    let parts = load_message(base, production, detail, |s| cx.string(s).upcast());
    let text = cx.empty_array();
    for (i, part) in parts.into_iter().enumerate() {
        text.set(cx, i as u32, part)?;
    }
    let join = text.get::<JsFunction, _, _>(cx, "join")?;
    let separator = cx.string("");
    join.call(cx, text, [separator.upcast()])
}
