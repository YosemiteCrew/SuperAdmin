use crate::invitepages;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn invite_presentation(status: Json<invitepages::Status>) -> Json<invitepages::Presentation> {
    Json(invitepages::presentation(status.0))
}

#[neon::export]
fn invitation_status(cx: &mut FunctionContext) -> NeonResult<Json<invitepages::Status>> {
    let recorded = cx.argument::<JsFunction>(0)?;
    let timing = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    invitepages::status(
        cx,
        |cx, name| {
            let field = cx.string(name);
            let value = recorded.call(cx, receiver, [field.upcast()])?;
            Ok(value.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
        },
        |cx| {
            let pair = timing
                .call(cx, receiver, [])?
                .downcast_or_throw::<JsArray, _>(cx)?;
            let now = pair.get::<JsNumber, _, _>(cx, 0)?.value(cx);
            let expires_at = pair.get::<JsNumber, _, _>(cx, 1)?.value(cx);
            Ok((now, expires_at))
        },
    )
    .map(Json)
}

#[neon::export]
fn invitation_entry<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(status), create) = cx.args::<(Json<invitepages::Status>, Handle<JsFunction>)>()?;
    invitepages::entry(status, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn invitation_register<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let form = cx.argument::<JsValue>(0)?;
    let rows = cx.argument::<JsArray>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let contents = crate::invitations::has_rows(f64::from(rows.len(cx))).then_some(rows.upcast());
    invitepages::register(form, contents, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn invitation_letter<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(status), create) =
        cx.args::<(Json<Option<invitepages::Status>>, Handle<JsFunction>)>()?;
    invitepages::letter(status, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}
