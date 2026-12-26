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
        render(cx, create, component, props, children)
    })
}

fn render<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    component: Handle<'a, JsValue>,
    props: serde_json::Value,
    children: Vec<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    let mut args = vec![component, Json(props).try_into_js(cx)?.upcast()];
    args.extend(children);
    let receiver = cx.undefined();
    create.call(cx, receiver, args)
}

#[neon::export]
fn dashboard_loading<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    crate::views::dashboard_loading(|tag, props, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, children)
    })
}
