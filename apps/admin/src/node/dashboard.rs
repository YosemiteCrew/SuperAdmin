use crate::dashboard;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn dashboard_fetch() -> Json<dashboard::Fetch> {
    Json(dashboard::fetch())
}

#[neon::export]
fn dashboard_approvals(count: Json<Option<usize>>) -> Json<dashboard::Stat> {
    Json(dashboard::approvals(count.0))
}

#[neon::export]
fn dashboard_sample_hint(fetched: f64) -> Json<Option<String>> {
    Json(dashboard::sample_hint(fetched as usize))
}

#[neon::export]
fn dashboard_signups(cx: &mut FunctionContext) -> NeonResult<Json<dashboard::Signups>> {
    let now = cx.argument::<JsNumber>(0)?.value(cx);
    let times = cx.argument::<JsArray>(1)?;
    let fetched = cx.argument::<JsNumber>(2)?.value(cx) as usize;
    let recent = cx.argument::<JsNumber>(3)?.value(cx) as usize;
    let mut joined = Vec::with_capacity(times.len(cx) as usize);
    for i in 0..times.len(cx) {
        let time = times.get_value(cx, i)?;
        joined.push(
            time.downcast::<JsNumber, _>(cx)
                .map_or(f64::NAN, |n| n.value(cx)),
        );
    }
    Ok(Json(dashboard::signups(now, &joined, fetched, recent)))
}

#[neon::export]
fn dashboard_latest(cx: &mut FunctionContext) -> NeonResult<Json<dashboard::Latest>> {
    let value = cx.argument::<JsValue>(0)?;
    let ms = if value.is_a::<JsUndefined, _>(cx) {
        None
    } else {
        Some(
            value
                .downcast::<JsNumber, _>(cx)
                .map_or(f64::NAN, |n| n.value(cx)),
        )
    };
    Ok(Json(dashboard::latest(ms)))
}

#[neon::export]
fn dashboard_relative(now: f64, ms: f64) -> Json<Option<String>> {
    Json(dashboard::relative(now, ms))
}

#[neon::export]
fn dashboard_initials(cx: &mut FunctionContext) -> NeonResult<String> {
    Ok(dashboard::initials(
        &cx.argument::<JsString>(0)?.to_utf16(cx),
    ))
}

#[neon::export]
fn dashboard_tone(cx: &mut FunctionContext) -> NeonResult<f64> {
    Ok(f64::from(dashboard::tone(
        &cx.argument::<JsString>(0)?.to_utf16(cx),
    )))
}

#[neon::export]
fn dashboard_methods(cx: &mut FunctionContext) -> NeonResult<Json<Vec<usize>>> {
    let array = cx.argument::<JsArray>(0)?;
    let mut ids = Vec::with_capacity(array.len(cx) as usize);
    for i in 0..array.len(cx) {
        ids.push(array.get::<JsString, _, _>(cx, i)?.to_utf16(cx));
    }
    Ok(Json(dashboard::methods(&ids)))
}

#[neon::export]
fn dashboard_overview<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(data), panels, create, link) = cx.args::<(
        Json<dashboard::Overview>,
        Handle<JsValue>,
        Handle<JsFunction>,
        Handle<JsValue>,
    )>()?;
    dashboard::overview(data, panels, |tag, props, children| {
        let component = if tag == "Link" {
            link
        } else {
            cx.string(tag).upcast()
        };
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn analytics_overview<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(data), panels, create) =
        cx.args::<(Json<dashboard::Growth>, Handle<JsValue>, Handle<JsFunction>)>()?;
    dashboard::growth(data, panels, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn dashboard_signup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsString>(0)?.to_utf16(cx);
    let create = cx.argument::<JsFunction>(1)?;
    dashboard::signup(&id, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn dashboard_panels<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let rows = cx.argument::<JsValue>(0)?;
    let rows = if rows.is_a::<JsNull, _>(cx) {
        None
    } else {
        Some(rows.downcast_or_throw::<JsArray, _>(cx)?.upcast())
    };
    let timeline = cx.argument::<JsValue>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let link = cx.argument::<JsValue>(3)?;
    dashboard::recent(rows, timeline, |tag, props, children| {
        let component = if tag == "Link" {
            link
        } else {
            cx.string(tag).upcast()
        };
        super::views::render(cx, create, component, props, None, children)
    })
}
