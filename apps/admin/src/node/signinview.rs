use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn sign_in_view() -> Json<serde_json::Value> {
    Json(crate::signinview::sign_in_view())
}

#[neon::export]
fn guest_layout<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let image = cx.argument::<JsValue>(2)?;
    let main = cx.argument::<JsFunction>(3)?;
    let receiver = cx.undefined();
    crate::signinview::guest_layout(|tag, props, children| {
        let props = Json(props).try_into_js(cx)?;
        let component = match tag {
            "main" => return main.call(cx, receiver, [props]),
            "Link" => link,
            "Image" => image,
            _ => cx.string(tag).upcast(),
        };
        let mut args = vec![component, props.upcast()];
        args.extend(children);
        create.call(cx, receiver, args)
    })
}
