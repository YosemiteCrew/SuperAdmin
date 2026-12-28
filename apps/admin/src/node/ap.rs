use crate::ap;
use neon::prelude::*;
use neon::types::JsDate;
use neon::types::extract::Json;

#[neon::export]
fn ap_listing() -> Json<ap::Listing> {
    Json(ap::listing())
}

fn read_counts(cx: &mut FunctionContext) -> NeonResult<ap::Counts> {
    let rows = cx.argument::<JsArray>(0)?;
    let clock = cx.argument::<JsFunction>(1)?;
    let mut counts = ap::Counts::default();
    for i in 0..rows.len(cx) {
        cx.execute_scoped(|mut cx| -> NeonResult<()> {
            let row = rows.get::<JsObject, _, _>(&mut cx, i)?;
            let revoked = row.get_value(&mut cx, "revokedAt")?;
            if revoked.is_a::<JsNull, _>(&mut cx) {
                let expiry = row
                    .get::<JsDate, _, _>(&mut cx, "expiresAt")?
                    .value(&mut cx);
                let receiver = cx.undefined();
                let now = clock
                    .call(&mut cx, receiver, [])?
                    .downcast_or_throw::<JsNumber, _>(&mut cx)?;
                counts.record(Some((expiry, now.value(&mut cx))));
            } else {
                counts.record(None);
            }
            Ok(())
        })?;
    }
    Ok(counts)
}

#[neon::export]
fn ap_counts(cx: &mut FunctionContext) -> NeonResult<Json<ap::Counts>> {
    read_counts(cx).map(Json)
}

#[neon::export]
fn ap_overview<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let counts = read_counts(cx)?;
    let rows = cx.argument::<JsArray>(0)?;
    let total = rows.len(cx);
    let component = cx.argument::<JsValue>(2)?;
    let create = cx.argument::<JsFunction>(3)?;
    let props = cx.empty_object();
    props.set(cx, "tokens", rows)?;
    let receiver = cx.undefined();
    let table = create.call(cx, receiver, [component, props.upcast()])?;
    let labels = ap::SUMMARY_LABELS.map(|label| cx.string(label).upcast());
    ap::overview(total, counts, labels, table, |tag, props, children| {
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn ap_revocations() -> Json<ap::Revocations> {
    Json(ap::revocations())
}

// Read only the selected field. Avoid serializing the entire result set across
// the bridge or retaining a native handle for each row in a large list.
#[neon::export]
fn ap_revoked_ids<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsArray> {
    let rows = cx.argument::<JsArray>(0)?;
    let count = rows.len(cx);
    let ids = JsArray::new(cx, count as usize);
    for index in 0..count {
        cx.execute_scoped(|mut cx| {
            let row = rows.get::<JsObject, _, _>(&mut cx, index)?;
            let id = row.get_value(&mut cx, "id")?;
            ids.set(&mut cx, index, id)
        })?;
    }
    Ok(ids)
}

#[neon::export]
fn ap_signing_key(configured: bool) -> Json<ap::SigningKey> {
    Json(ap::signing_key(configured))
}
