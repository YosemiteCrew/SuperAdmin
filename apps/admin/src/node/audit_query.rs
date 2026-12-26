use crate::audit;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn audit_day_bound<'a>(cx: &mut FunctionContext<'a>, ms: f64, end: bool) -> JsResult<'a, JsValue> {
    Ok(match audit::day_bound(ms, end) {
        Some(value) => cx.number(value).upcast(),
        None => cx.undefined().upcast(),
    })
}

#[neon::export]
fn audit_requested_page(value: f64) -> f64 {
    audit::requested_page(value)
}

#[neon::export]
fn audit_href<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let query = cx.argument::<JsObject>(0)?;
    let action = query.get::<JsString, _, _>(cx, "action")?.value(cx);
    let search = query.get::<JsString, _, _>(cx, "search")?.value(cx);
    let from = query.get::<JsString, _, _>(cx, "from")?.value(cx);
    let to = query.get::<JsString, _, _>(cx, "to")?.value(cx);
    let page = query.get::<JsNumber, _, _>(cx, "page")?;
    let number = page.to_string(cx)?.value(cx);
    let href = audit::href(&action, &search, &from, &to, page.value(cx), &number);
    Ok(cx.string(href))
}

#[neon::export]
fn audit_where<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let options = cx.argument::<JsObject>(0)?;
    let search = options.get_value(cx, "search")?;
    let search = if search.is_a::<JsNull, _>(cx) || search.is_a::<JsUndefined, _>(cx) {
        String::new()
    } else {
        search.downcast_or_throw::<JsString, _>(cx)?.value(cx)
    };
    let action = options.get_value(cx, "action")?;
    let from = options.get_value(cx, "from")?;
    let to = options.get_value(cx, "to")?;
    let filter = audit::database_filter(
        super::string(cx, action),
        &search,
        super::number(cx, from),
        super::number(cx, to),
    );
    let result = cx.empty_object();
    if let Some(action) = filter.action {
        let value = cx.string(action);
        result.set(cx, "action", value)?;
    }
    if !filter.bounds.is_empty() {
        let at = cx.empty_object();
        let date = cx.global::<JsFunction>("Date")?;
        for (name, time) in filter.bounds {
            let ms = cx.number(time);
            let value = date.construct(cx, [ms.upcast()])?;
            at.set(cx, name, value)?;
        }
        result.set(cx, "at", at)?;
    }
    if let Some(search) = filter.alternatives {
        let alternatives = Json(search).try_into_js(cx)?;
        result.set(cx, "OR", alternatives)?;
    }
    Ok(result)
}
