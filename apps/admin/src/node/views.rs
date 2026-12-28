use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn missing_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let standalone = cx.argument::<JsBoolean>(0)?.value(cx);
    let create = cx.argument::<JsFunction>(1)?;
    let link = cx.argument::<JsValue>(2)?;
    crate::views::missing_page(standalone, |tag, props, children| {
        let component = if tag == "Link" {
            link
        } else {
            cx.string(tag).upcast()
        };
        render(cx, create, component, props, None, children)
    })
}

fn render<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    component: Handle<'a, JsValue>,
    props: serde_json::Value,
    key: Option<Handle<'a, JsValue>>,
    children: Vec<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    let props = Json(props).try_into_js(cx)?;
    if let Some(key) = key {
        props
            .downcast_or_throw::<JsObject, _>(cx)?
            .set(cx, "key", key)?;
    }
    let mut args = vec![component, props.upcast()];
    args.extend(children);
    let receiver = cx.undefined();
    create.call(cx, receiver, args)
}

#[neon::export]
fn dashboard_loading<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    crate::views::dashboard_loading(|tag, props, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn note_history<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let format_time = cx.argument::<JsFunction>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let mut notes = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let id = row.get_value(cx, "id")?;
        let author = row.get_value(cx, "actorEmail")?;
        let at = row.get_value(cx, "at")?;
        let time = format_time.call(cx, receiver, [at])?;
        let content = row.get_value(cx, "content")?;
        notes.push(crate::views::Note {
            id,
            author,
            time,
            content,
        });
    }
    crate::views::note_history(notes, |tag, props, key, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, key, children)
    })
}

#[neon::export]
fn consent_trail<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let mut events = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let policy = row.get_value(cx, "policyVersion")?;
        let missing = policy.is_a::<JsNull, _>(cx) || policy.is_a::<JsUndefined, _>(cx);
        events.push(crate::views::ConsentRow {
            id: row.get_value(cx, "id")?,
            time: row.get_value(cx, "time")?,
            category: row.get_value(cx, "category")?,
            decision: row.get_value(cx, "decision")?,
            source: row.get_value(cx, "source")?,
            policy: (!missing).then_some(policy),
        });
    }
    crate::views::consent_trail(events, |tag, props, key, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, key, children)
    })
}
