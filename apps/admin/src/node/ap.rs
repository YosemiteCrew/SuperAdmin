use crate::ap;
use neon::prelude::*;
use neon::types::extract::Json;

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
