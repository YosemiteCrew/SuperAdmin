use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn forbidden_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let icon = cx.argument::<JsValue>(1)?;
    let button = cx.argument::<JsValue>(2)?;
    let receiver = cx.undefined();
    crate::forbidden::forbidden_page(|tag, props, children| {
        let component = match tag {
            "Lock" => icon,
            "SignOutButton" => button,
            _ => cx.string(tag).upcast(),
        };
        let mut args = vec![component, Json(props).try_into_js(cx)?.upcast()];
        args.extend(children);
        create.call(cx, receiver, args)
    })
}
