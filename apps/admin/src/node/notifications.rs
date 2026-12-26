use crate::notifications::{self, Embed};
use neon::prelude::*;

fn payload<'a, const N: usize>(
    cx: &mut FunctionContext<'a>,
    data: Embed<Handle<'a, JsValue>, N>,
) -> JsResult<'a, JsObject> {
    let fields = cx.empty_array();
    for (index, field) in data.fields.into_iter().enumerate() {
        let item = cx.empty_object();
        let name = cx.string(field.name);
        let inline = cx.boolean(field.inline);
        item.set(cx, "name", name)?;
        item.set(cx, "value", field.value)?;
        item.set(cx, "inline", inline)?;
        fields.set(cx, index as u32, item)?;
    }
    let embed = cx.empty_object();
    let title = cx.string(data.title);
    let color = cx.number(data.color);
    embed.set(cx, "title", title)?;
    embed.set(cx, "color", color)?;
    embed.set(cx, "fields", fields)?;
    embed.set(cx, "timestamp", data.timestamp)?;
    let embeds = cx.empty_array();
    embeds.set(cx, 0, embed)?;
    let result = cx.empty_object();
    result.set(cx, "embeds", embeds)?;
    Ok(result)
}

#[neon::export]
fn account_notification<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let decision = cx.argument::<JsString>(0)?.value(cx);
    let data = notifications::account(&decision, cx.argument(1)?, cx.argument(2)?, cx.argument(3)?);
    payload(cx, data)
}

#[neon::export]
fn bulk_notification<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let decision = cx.argument::<JsString>(0)?.value(cx);
    let data = notifications::bulk(&decision, cx.argument(1)?, cx.argument(2)?, cx.argument(3)?);
    payload(cx, data)
}

#[neon::export]
fn campaign_notification<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let data = notifications::campaign(
        cx.argument(0)?,
        cx.argument(1)?,
        cx.argument(2)?,
        cx.argument(3)?,
    );
    payload(cx, data)
}
