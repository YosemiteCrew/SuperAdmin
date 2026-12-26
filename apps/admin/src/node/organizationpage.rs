use crate::organizationpage;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

fn scalar(cx: &mut FunctionContext, index: usize) -> NeonResult<String> {
    let value = cx.argument::<JsValue>(index)?;
    Ok(super::string(cx, value).unwrap_or_default())
}

#[neon::export]
fn organization_page_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let status = scalar(cx, 0)?;
    let raw = cx.argument::<JsValue>(1)?;
    let search = if let Ok(term) = raw.downcast::<JsString, _>(cx) {
        let prototype = cx
            .global::<JsFunction>("String")?
            .get::<JsObject, _, _>(cx, "prototype")?;
        prototype
            .get::<JsFunction, _, _>(cx, "trim")?
            .call(cx, term, [])?
            .downcast_or_throw::<JsString, _>(cx)?
    } else {
        cx.string("")
    };
    let demo = scalar(cx, 2)?;
    let env = scalar(cx, 3)?;
    let keys = cx
        .argument::<JsArray>(4)?
        .to_vec(cx)?
        .into_iter()
        .map(|key| Ok(key.downcast_or_throw::<JsString, _>(cx)?.value(cx)))
        .collect::<NeonResult<Vec<_>>>()?;
    let default = scalar(cx, 5)?;
    let term = String::from_utf16_lossy(&search.to_utf16(cx));
    let navigation = organizationpage::navigation(&status, &term, &demo, &env, &keys, &default);
    let plan = Json(navigation).try_into_js(cx)?;
    let result = cx.empty_object();
    result.set(cx, "navigation", plan)?;
    result.set(cx, "searchTerm", search)?;
    Ok(result)
}

#[neon::export]
fn organization_page_view(cx: &mut FunctionContext) -> NeonResult<Json<organizationpage::View>> {
    let failed = cx.argument::<JsBoolean>(0)?.value(cx);
    let total = if failed {
        0.0
    } else {
        cx.argument::<JsArray>(1)?.len(cx) as f64
    };
    let (pending, matches) = if total == 0.0 {
        (0.0, 0.0)
    } else {
        let counts = cx.argument::<JsObject>(2)?;
        let pending = counts.get::<JsNumber, _, _>(cx, "pending")?.value(cx);
        (pending, cx.argument::<JsArray>(3)?.len(cx) as f64)
    };
    Ok(Json(organizationpage::view(
        failed, total, pending, matches,
    )))
}
