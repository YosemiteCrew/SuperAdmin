use crate::reels;
use neon::prelude::*;

fn project<'cx>(
    cx: &mut FunctionContext<'cx>,
    fields: reels::Projection,
) -> JsResult<'cx, JsObject> {
    let source = cx.argument::<JsObject>(0)?;
    let mut entries = Vec::with_capacity(fields.len());
    for (key, name) in fields {
        let value = source.get_value(cx, key)?;
        let text = if value.is_a::<JsString, _>(cx) || value.is_a::<JsNumber, _>(cx) {
            value.to_string(cx)?
        } else {
            cx.string("")
        };
        entries.push((name, text.upcast()));
    }
    super::export_row(cx, entries)
}

#[neon::export]
fn reels_profile<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    project(cx, reels::PROFILE)
}

#[neon::export]
fn reels_upload_target<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    project(cx, reels::UPLOAD_TARGET)
}

#[neon::export]
fn reels_container_status<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    project(cx, reels::CONTAINER_STATUS)
}

#[neon::export]
fn reels_publishing_limit<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    let data = cx.argument::<JsValue>(0)?;
    let mut usage = None;
    let mut total = None;
    if let Ok(rows) = data.downcast::<JsArray, _>(cx)
        && let Ok(row) = rows.get_value(cx, 0)?.downcast::<JsObject, _>(cx)
        && !row.is_a::<JsFunction, _>(cx)
    {
        let value = row.get_value(cx, "quota_usage")?;
        usage = super::number(cx, value);
        if let Ok(config) = row.get_value(cx, "config")?.downcast::<JsObject, _>(cx)
            && !config.is_a::<JsFunction, _>(cx)
        {
            let value = config.get_value(cx, "quota_total")?;
            total = super::number(cx, value);
        }
    }
    let (used, cap) = reels::publishing_limit(usage, total);
    let used = cx.number(used).upcast();
    let cap = cx.number(cap).upcast();
    super::export_row(cx, vec![("used", used), ("cap", cap)])
}

fn fields<'cx>(
    cx: &mut FunctionContext<'cx>,
    url: Option<Handle<'cx, JsValue>>,
) -> JsResult<'cx, JsObject> {
    let offset = usize::from(url.is_some());
    let caption = cx.argument::<JsValue>(offset)?;
    let share = cx.argument::<JsValue>(offset + 1)?;
    let entries = reels::creation_fields(url, caption, share, |s| cx.string(s).upcast());
    super::export_row(cx, entries.into())
}

#[neon::export]
fn reels_resumable_fields<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    fields(cx, None)
}

#[neon::export]
fn reels_url_fields<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsObject> {
    let url = cx.argument::<JsValue>(0)?;
    fields(cx, Some(url))
}
