use crate::compose;
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::{Value, json};

fn invalid<'a>(cx: &mut FunctionContext<'a>, error: &str) -> JsResult<'a, JsObject> {
    let result = cx.empty_object();
    result.prop(cx, "error").set(error)?;
    Ok(result)
}

#[neon::export]
fn campaign_draft<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let subject = cx.argument::<JsValue>(0)?;
    let body = cx.argument::<JsValue>(1)?;
    let audience = cx.argument::<JsValue>(2)?;
    let units = |cx: &mut FunctionContext, v: Handle<JsValue>| {
        v.downcast::<JsString, _>(cx)
            .map(|s| s.to_utf16(cx))
            .unwrap_or_default()
    };
    let draft = compose::draft(
        &units(cx, subject),
        &units(cx, body),
        &super::string(cx, audience).unwrap_or_default(),
    );
    let draft = match draft {
        Ok(draft) => draft,
        Err(error) => return invalid(cx, error),
    };

    // Use the original JS strings: the preview may end on a lone high surrogate.
    let string = cx.global::<JsFunction>("String")?;
    let prototype = string.get::<JsObject, _, _>(cx, "prototype")?;
    let slice = prototype.get::<JsFunction, _, _>(cx, "slice")?;
    let result = cx.empty_object();
    let preview = draft.body.start..draft.preview_end;
    for (key, value, range) in [
        ("subject", subject, draft.subject),
        ("body", body, draft.body),
        ("preview", body, preview),
    ] {
        let (Ok(start), Ok(end)) = (u32::try_from(range.start), u32::try_from(range.end)) else {
            return cx.throw_range_error("Invalid campaign text range");
        };
        let start = cx.number(start);
        let end = cx.number(end);
        let text = slice.call(cx, value, [start.upcast(), end.upcast()])?;
        result.set(cx, key, text)?;
    }
    result.set(cx, "audience", audience)?;
    Ok(result)
}

#[neon::export]
fn campaign_delivery<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let draft = cx.argument::<JsObject>(0)?;
    let emails = cx.argument::<JsValue>(1)?;
    let count = emails
        .downcast::<JsArray, _>(cx)
        .ok()
        .map(|list| list.len(cx));
    if let Some(message) = compose::recipient_error(count) {
        return invalid(cx, message);
    }
    let result = cx.empty_object();
    result.set(cx, "emails", emails)?;
    for key in ["subject", "body"] {
        let value = draft.get_value(cx, key)?;
        result.set(cx, key, value)?;
    }
    Ok(result)
}

#[neon::export]
fn campaign_receipt<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let draft = cx.argument::<JsObject>(0)?;
    let actor = cx.argument::<JsString>(1)?;
    let email = cx.argument::<JsValue>(2)?;
    let sender = if email.is_a::<JsNull, _>(cx) || email.is_a::<JsUndefined, _>(cx) {
        actor.upcast()
    } else {
        email
    };
    let sent = cx.argument::<JsNumber>(3)?;
    let failed = cx.argument::<JsNumber>(4)?;
    let at = cx.argument::<JsNumber>(5)?;
    let subject = draft.get_value(cx, "subject")?;
    let record = cx.empty_object();
    record.set(cx, "subject", subject)?;
    for key in ["preview", "audience"] {
        let value = draft.get_value(cx, key)?;
        record.set(cx, key, value)?;
    }
    record.set(cx, "sentCount", sent)?;
    record.set(cx, "failedCount", failed)?;
    record.set(cx, "sentAt", at)?;
    record.set(cx, "sentBy", actor)?;
    record.set(cx, "sentByEmail", sender)?;
    let notice = cx.empty_object();
    notice.set(cx, "subject", subject)?;
    notice.set(cx, "sentCount", sent)?;
    notice.set(cx, "sentByEmail", sender)?;
    let receipt = cx.empty_object();
    receipt.set(cx, "record", record)?;
    receipt.set(cx, "notice", notice)?;
    Ok(receipt)
}

#[neon::export]
fn campaign_query() -> Json<Value> {
    Json(json!({"orderBy":[{"sentAt":"desc"},{"id":"desc"}],"take":compose::HISTORY_LIMIT}))
}

#[neon::export]
fn is_legacy_campaign(cx: &mut FunctionContext) -> NeonResult<bool> {
    let value = cx.argument::<JsValue>(0)?;
    let Ok(row) = value.downcast::<JsObject, _>(cx) else {
        return Ok(false);
    };
    Ok(!value.is_a::<JsFunction, _>(cx)
        && row.get_value(cx, "id")?.is_a::<JsString, _>(cx)
        && row.get_value(cx, "subject")?.is_a::<JsString, _>(cx)
        && row.get_value(cx, "sentAt")?.is_a::<JsNumber, _>(cx)
        && row.get_value(cx, "sentBy")?.is_a::<JsString, _>(cx))
}

#[neon::export]
fn merge_campaigns<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let rows = cx.argument::<JsArray>(0)?;
    let mut keyed = Vec::new();
    for index in 0..rows.len(cx) {
        let row = rows.get::<JsObject, _, _>(cx, index)?;
        let id = row.get::<JsString, _, _>(cx, "id")?.to_utf16(cx);
        keyed.push((id, row));
    }
    let result = cx.empty_array();
    for (i, row) in compose::merge(keyed).into_iter().enumerate() {
        result.set(cx, i as u32, row)?;
    }
    // Preserve the host's stable sort and locale comparison, including ties on invalid dates.
    let compare = JsFunction::new(cx, |mut cx| {
        let a = cx.argument::<JsObject>(0)?;
        let b = cx.argument::<JsObject>(1)?;
        let delta = b.get::<JsNumber, _, _>(&mut cx, "sentAt")?.value(&mut cx)
            - a.get::<JsNumber, _, _>(&mut cx, "sentAt")?.value(&mut cx);
        if delta != 0.0 && !delta.is_nan() {
            return Ok(cx.number(delta).upcast::<JsValue>());
        }
        let left = b.get_value(&mut cx, "id")?;
        let right = a.get_value(&mut cx, "id")?;
        let string = cx.global::<JsFunction>("String")?;
        let prototype = string.get::<JsObject, _, _>(&mut cx, "prototype")?;
        prototype
            .get::<JsFunction, _, _>(&mut cx, "localeCompare")?
            .call(&mut cx, left, [right])
    })?;
    result
        .get::<JsFunction, _, _>(cx, "sort")?
        .call(cx, result, [compare.upcast()])?;
    let count = result.len(cx).min(compose::HISTORY_LIMIT as u32);
    let length = cx.number(count);
    result.set(cx, "length", length)?;
    Ok(result)
}
