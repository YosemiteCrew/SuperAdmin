use crate::shellpages::{self, Campaign};
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

fn render<'a>(cx: &mut FunctionContext<'a>, screen: Option<Campaign>) -> JsResult<'a, JsNumber> {
    let create = cx.argument::<JsFunction>(0)?;
    let receiver = cx.undefined();
    let mut draw =
        |tag: &'static str, props: serde_json::Value, children: Vec<Handle<'a, JsNumber>>| {
            let mut args = vec![
                cx.string(tag).upcast(),
                Json(props).try_into_js(cx)?.upcast(),
            ];
            args.extend(children.into_iter().map(|child| child.upcast::<JsValue>()));
            create
                .call(cx, receiver, args)?
                .downcast_or_throw::<JsNumber, _>(cx)
        };
    match screen {
        None => shellpages::dashboard(&mut draw),
        Some(page) => shellpages::campaign(page, &mut draw),
    }
}

#[neon::export]
fn dashboard_shell<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsNumber> {
    render(cx, None)
}

#[neon::export]
fn compose_screen<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsNumber> {
    render(cx, Some(Campaign::Compose))
}

#[neon::export]
fn discord_screen<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsNumber> {
    render(cx, Some(Campaign::Discord))
}
