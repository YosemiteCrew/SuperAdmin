use crate::contactlinks;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn contact_lookups(keys: Json<Vec<u32>>) -> Json<Vec<usize>> {
    Json(contactlinks::lookups(&keys.0))
}

#[neon::export]
fn contact_select<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsUndefined> {
    let wanted = cx.argument::<JsNumber>(0)?.value(cx) as u32;
    let find = cx.argument::<JsFunction>(1)?;
    let project = cx.argument::<JsFunction>(2)?;
    let matches = JsFunction::new(cx, move |mut cx| {
        let candidate = cx
            .argument::<JsValue>(0)?
            .downcast::<JsNumber, _>(&mut cx)
            .ok()
            .map(|n| n.value(&mut cx) as u32);
        Ok(cx.boolean(contactlinks::matches(wanted, candidate)))
    })?;
    let receiver = cx.undefined();
    contactlinks::select(
        cx,
        |cx| {
            let found = find.call(cx, receiver, [matches.upcast()])?;
            Ok::<_, neon::result::Throw>(found.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
        },
        |cx| project.call(cx, receiver, []).map(|_| ()),
    )?;
    Ok(receiver)
}

#[neon::export]
fn contact_linked(present: Json<Vec<bool>>) -> Json<Vec<usize>> {
    Json(contactlinks::linked(&present.0))
}
