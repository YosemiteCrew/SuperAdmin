use crate::crmpages;
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::Value;

#[neon::export]
fn crm_overview(plunk: bool, discord: bool) -> Json<crmpages::Overview> {
    Json(crmpages::overview(plunk, discord))
}

#[neon::export]
fn crm_show_failures(count: f64) -> bool {
    crmpages::show_failures(count)
}

#[neon::export]
fn crm_queue(cx: &mut FunctionContext) -> NeonResult<Json<Value>> {
    let statuses = cx.argument::<JsArray>(0)?;
    let keys = (0..statuses.len(cx))
        .map(|i| Ok(statuses.get::<JsString, _, _>(cx, i)?.value(cx)))
        .collect::<NeonResult<Vec<_>>>()?;
    let raw = cx.argument::<JsValue>(1)?;
    let input = super::string(cx, raw);
    Ok(Json(serde_json::json!(crmpages::queue(
        &keys,
        input.as_deref()
    ))))
}

#[neon::export]
fn crm_initials(mask: String) -> Json<Vec<usize>> {
    Json(crmpages::initials(&mask))
}

#[neon::export]
fn crm_card(cx: &mut FunctionContext) -> NeonResult<Json<crmpages::Card>> {
    let points = cx.argument::<JsArray>(0)?;
    let colors = cx.argument::<JsNumber>(1)?.value(cx) as u32;
    let codes = (0..points.len(cx))
        .map(|i| Ok(points.get::<JsNumber, _, _>(cx, i)?.value(cx) as u32))
        .collect::<NeonResult<Vec<_>>>()?;
    Ok(Json(crmpages::card(&codes, colors)))
}

#[neon::export]
fn crm_empty(list: String, size: f64) -> Json<Option<&'static str>> {
    Json(crmpages::empty_message(&list, size))
}

fn property<'a>(cx: &mut FunctionContext<'a>, value: Value) -> JsResult<'a, JsValue> {
    use neon::types::extract::TryIntoJs;
    Json(value).try_into_js(cx)
}

#[neon::export]
fn crm_campaigns<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let mail = cx.argument::<JsBoolean>(0)?.value(cx);
    let chat = cx.argument::<JsBoolean>(1)?.value(cx);
    let size = cx.argument::<JsNumber>(2)?.value(cx);
    let limit = cx.argument::<JsString>(3)?.value(cx);
    let create = cx.argument::<JsFunction>(4)?;
    let parts = cx.argument::<JsObject>(5)?;
    let fields = cx.argument::<JsObject>(6)?;
    crmpages::campaigns(mail, chat, size, &limit, |tag, props, mut children| {
        let component = match tag {
            "Text" => return property(cx, props),
            "Endpoint" | "Channel" => {
                let value = fields.get_value(cx, tag)?;
                let attrs = property(cx, props)?.downcast_or_throw::<JsObject, _>(cx)?;
                let detail = if tag == "Channel" && value.is_a::<JsUndefined, _>(cx) {
                    attrs.get_value(cx, "title")?
                } else {
                    value
                };
                attrs.set(cx, "title", detail)?;
                let receiver = cx.undefined();
                let p = cx.string("p");
                return create.call(cx, receiver, [p.upcast(), attrs.upcast(), detail]);
            }
            "Sync" | "Link" | "Mail" | "Discord" => parts.get_value(cx, tag)?,
            "tbody" => {
                children.push(fields.get_value(cx, "rows")?);
                cx.string(tag).upcast()
            }
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn crm_campaign_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let fields = cx.argument::<JsObject>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let subject = fields.get_value(cx, "subject")?;
    let audience = fields.get_value(cx, "audience")?;
    let sent = fields.get_value(cx, "sentCount")?;
    let count = fields.get::<JsNumber, _, _>(cx, "failed")?.value(cx);
    let data = crmpages::CampaignLine {
        subject,
        audience,
        sent,
        failures: crmpages::show_failures(count)
            .then(|| fields.get_value(cx, "failedCount"))
            .transpose()?,
        when: fields.get_value(cx, "when")?,
        sender: fields.get_value(cx, "sentByEmail")?,
    };
    crmpages::campaign_line(data, |tag, props, children| {
        if tag == "Text" {
            return property(cx, props);
        }
        let key = (tag == "tr")
            .then(|| fields.get_value(cx, "id"))
            .transpose()?;
        let component = cx.string(tag).upcast();
        super::views::render(cx, create, component, props, key, children)
    })
}
