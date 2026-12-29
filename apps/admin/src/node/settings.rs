use crate::settings::{self, Outcome};
use neon::prelude::*;

#[neon::export]
fn clear_settings_session(cx: &mut FunctionContext) -> NeonResult<&'static str> {
    let remove = cx.argument::<JsFunction>(0)?;
    let receiver = cx.undefined();
    settings::clear_session(|name| {
        let key = cx.string(name);
        remove.call(cx, receiver, [key.upcast()])?;
        Ok(())
    })
}

fn result<'a>(cx: &mut FunctionContext<'a>, outcome: Outcome) -> JsResult<'a, JsObject> {
    let response = cx.empty_object();
    response.prop(cx, "ok").set(outcome == Outcome::Updated)?;
    response.prop(cx, "message").set(outcome.message())?;
    Ok(response)
}

#[neon::export]
fn settings_email<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let raw = cx.argument::<JsValue>(0)?;
    let receiver = cx.undefined();
    let email = if raw.is_a::<JsString, _>(cx) {
        cx.argument::<JsFunction>(1)?.call(cx, receiver, [raw])?
    } else {
        cx.string("").upcast()
    };
    let validate = cx.argument::<JsFunction>(2)?;
    let valid = validate
        .call(cx, receiver, [email])?
        .downcast_or_throw::<JsBoolean, _>(cx)?;
    if !valid.value(cx) {
        return result(cx, Outcome::Invalid);
    }
    let address = cx.empty_object();
    address.set(cx, "email", email)?;
    Ok(address)
}

#[neon::export]
fn settings_update<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let email = cx.argument::<JsString>(0)?;
    let find = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    let recipe = cx.string(settings::RECIPE);
    let method = find.call(cx, receiver, [recipe.upcast()])?;
    let Ok(method) = method.downcast::<JsObject, _>(cx) else {
        return result(cx, Outcome::NoLogin);
    };
    let current = cx
        .argument::<JsFunction>(2)?
        .call(cx, receiver, [method.upcast()])?;
    if current.strict_equals(cx, email) {
        return result(cx, Outcome::Unchanged);
    }
    let update = cx.empty_object();
    let id = method.get_value(cx, "recipeUserId")?;
    update.set(cx, "recipeUserId", id)?;
    update.set(cx, "email", email)?;
    Ok(update)
}

#[neon::export]
fn settings_outcome<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let matches = cx.argument::<JsFunction>(0)?;
    let receiver = cx.undefined();
    let outcome = settings::provider_outcome(|status| -> NeonResult<bool> {
        let name = cx.string(status);
        let matched = matches
            .call(cx, receiver, [name.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?;
        Ok(matched.value(cx))
    })?;
    let response = result(cx, outcome)?;
    let plan = cx.empty_object();
    plan.set(cx, "result", response)?;
    if outcome == Outcome::Updated {
        let caller = cx.argument::<JsValue>(1)?;
        let email = cx.argument::<JsValue>(2)?;
        let event = cx.empty_object();
        event.prop(cx, "action").set(settings::ACTION)?;
        event.set(cx, "actorId", caller)?;
        event.prop(cx, "targetType").set("user")?;
        event.set(cx, "targetId", caller)?;
        event.set(cx, "targetLabel", email)?;
        plan.set(cx, "audit", event)?;
        plan.prop(cx, "path").set(settings::SETTINGS)?;
    }
    Ok(plan)
}
