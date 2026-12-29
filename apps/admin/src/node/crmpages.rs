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
    let codes = point_codes(cx, points)?;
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

fn point_codes<'a>(
    cx: &mut FunctionContext<'a>,
    points: Handle<'a, JsArray>,
) -> NeonResult<Vec<u32>> {
    (0..points.len(cx))
        .map(|i| Ok(points.get::<JsNumber, _, _>(cx, i)?.value(cx) as u32))
        .collect()
}

fn optional<'a>(
    cx: &mut FunctionContext<'a>,
    object: Handle<'a, JsObject>,
    key: &str,
) -> NeonResult<Option<Handle<'a, JsValue>>> {
    let value = object.get_value(cx, key)?;
    Ok((!value.is_a::<JsUndefined, _>(cx)).then_some(value))
}

fn inbox_renderer<'a, 'b>(
    cx: &'b mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    link: Handle<'a, JsValue>,
    fields: Handle<'a, JsObject>,
) -> impl FnMut(&'static str, Value, Vec<Handle<'a, JsValue>>) -> JsResult<'a, JsValue> + 'b {
    move |tag, props, children| {
        let component = match tag {
            "Text" => return property(cx, props),
            "Rows" => return fields.get_value(cx, "rows"),
            "nav" => {
                #[derive(serde::Serialize)]
                struct Navigation<'a> {
                    #[serde(rename = "className")]
                    class: &'a Value,
                    #[serde(rename = "aria-label")]
                    label: &'a Value,
                }
                let attrs = Navigation {
                    class: &props["className"],
                    label: &props["aria-label"],
                };
                let node = cx.string(tag).upcast();
                return super::views::render(cx, create, node, attrs, None, children);
            }
            "Destination" => {
                let prefix = cx.string(props["href"].as_str().unwrap_or_default());
                let attrs = property(cx, props)?.downcast_or_throw::<JsObject, _>(cx)?;
                let receiver = cx.undefined();
                let destination = fields.get::<JsFunction, _, _>(cx, "destination")?;
                let href = destination.call(cx, receiver, [prefix.upcast::<JsValue>()])?;
                attrs.set(cx, "href", href)?;
                let mut args = vec![link, attrs.upcast()];
                args.extend(children);
                return create.call(cx, receiver, args);
            }
            "Link" => link,
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, component, props, None, children)
    }
}

#[neon::export]
fn crm_inbox<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let fields = cx.argument::<JsObject>(2)?;
    let tabs = fields.get::<JsArray, _, _>(cx, "tabs")?;
    let filters = (0..tabs.len(cx))
        .map(|i| {
            let tab = tabs.get::<JsObject, _, _>(cx, i)?;
            Ok(crmpages::StatusTab {
                key: tab.get::<JsString, _, _>(cx, "key")?.value(cx),
                href: tab.get::<JsString, _, _>(cx, "href")?.value(cx),
                active: tab.get::<JsBoolean, _, _>(cx, "active")?.value(cx),
                label: tab.get_value(cx, "label")?,
                count: optional(cx, tab, "count")?,
            })
        })
        .collect::<NeonResult<_>>()?;
    let size = fields.get::<JsNumber, _, _>(cx, "size")?.value(cx);
    let more = fields.get::<JsBoolean, _, _>(cx, "more")?.value(cx);
    crmpages::inbox(
        filters,
        size,
        more,
        inbox_renderer(cx, create, link, fields),
    )
}

#[neon::export]
fn crm_submission<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let fields = cx.argument::<JsObject>(2)?;
    let points = fields.get::<JsArray, _, _>(cx, "points")?;
    let person = crmpages::Contact {
        points: point_codes(cx, points)?,
        initials: fields.get_value(cx, "initials")?,
        name: fields.get_value(cx, "name")?,
        address: fields.get::<JsArray, _, _>(cx, "address")?.to_vec(cx)?,
        status: fields.get::<JsString, _, _>(cx, "status")?.value(cx),
        label: fields.get_value(cx, "label")?,
        control: fields.get_value(cx, "control")?,
    };
    let entry = crmpages::Submission {
        subject: optional(cx, fields, "subject")?,
        message: fields.get_value(cx, "message")?,
        flag: fields.get_value(cx, "flag")?,
        details: crmpages::ContactDates {
            stamp: fields.get::<JsString, _, _>(cx, "stamp")?.value(cx),
            date: fields.get_value(cx, "date")?,
            consent: optional(cx, fields, "consent")?,
            signup: optional(cx, fields, "signup")?,
        },
    };
    crmpages::request_card(person, entry, inbox_renderer(cx, create, link, fields))
}
