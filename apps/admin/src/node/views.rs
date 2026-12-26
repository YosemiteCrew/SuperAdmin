use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn missing_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let standalone = cx.argument::<JsBoolean>(0)?.value(cx);
    let create = cx.argument::<JsFunction>(1)?;
    let link = cx.argument::<JsValue>(2)?;
    let receiver = cx.undefined();
    crate::views::missing_page(standalone, |tag, props, children| {
        let component = if tag == "Link" {
            link
        } else {
            cx.string(tag).upcast()
        };
        let mut args = vec![component, Json(props).try_into_js(cx)?.upcast()];
        args.extend(children);
        create.call(cx, receiver, args)
    })
}
