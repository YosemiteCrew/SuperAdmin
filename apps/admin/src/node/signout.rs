use crate::signout::{self, Effect, Origin};
use neon::prelude::*;

#[neon::export]
fn same_app_origin(cx: &mut FunctionContext) -> NeonResult<bool> {
    let origin = cx.argument::<JsValue>(0)?;
    let request = cx.argument::<JsFunction>(1)?;
    let public = cx.argument::<JsFunction>(2)?;
    let this = cx.undefined();
    let present = cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [origin])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx);
    Ok(signout::same_origin(present, |source| {
        cx.try_catch(|cx| {
            let value = match source {
                Origin::Request => request.call(cx, this, [origin])?,
                Origin::Public => public.call(cx, this, [])?,
            };
            Ok(value.downcast_or_throw::<JsString, _>(cx)?.to_utf16(cx))
        })
    }))
}

#[neon::export]
fn signout_response<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let allowed = cx.argument::<JsBoolean>(0)?.value(cx);
    let production = cx.argument::<JsBoolean>(1)?.value(cx);
    let deny = cx.argument::<JsFunction>(2)?;
    let redirect = cx.argument::<JsFunction>(3)?;
    let append = cx.argument::<JsFunction>(4)?;
    let this = cx.undefined();
    let mut response = this.upcast();
    signout::respond(allowed, production, |effect| {
        match effect {
            Effect::Deny(status, message) => {
                let status = cx.number(status);
                let message = cx.string(message);
                response = deny.call(cx, this, [status.upcast(), message.upcast()])?;
            }
            Effect::RedirectToAuth => {
                response = redirect.call(cx, this, [])?;
            }
            Effect::Append(name, value) => {
                let name = cx.string(name);
                let value = cx.string(value);
                append.call(cx, this, [response, name.upcast(), value.upcast()])?;
            }
        }
        Ok(())
    })?;
    Ok(response)
}
