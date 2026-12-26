use crate::approvals::{self, Card, Node};
use neon::prelude::*;
use neon::types::extract::Json;

type Item<'a> = Handle<'a, JsValue>;

#[neon::export]
fn approvals_query(cx: &mut FunctionContext) -> NeonResult<Json<approvals::Query>> {
    let demo = cx.argument::<JsValue>(0)?;
    let env = cx.argument::<JsValue>(1)?;
    let keys = cx.argument::<JsArray>(2)?;
    let fallback = cx.argument::<JsString>(3)?.value(cx);
    let keys = (0..keys.len(cx))
        .map(|i| Ok(keys.get::<JsString, _, _>(cx, i)?.value(cx)))
        .collect::<NeonResult<Vec<_>>>()?;
    Ok(Json(approvals::query(
        super::string(cx, demo).as_deref(),
        super::string(cx, env).as_deref(),
        &keys,
        &fallback,
    )))
}

fn render<'a>(
    cx: &mut FunctionContext<'a>,
    ui: Handle<'a, JsObject>,
    create: Handle<'a, JsFunction>,
    node: Node<Item<'a>>,
) -> JsResult<'a, JsValue> {
    Ok(match node {
        Node::Text(s) => cx.string(s).upcast(),
        Node::Value(value) => value,
        Node::List(items) => {
            let array = JsArray::new(cx, items.len());
            for (index, item) in items.into_iter().enumerate() {
                let item = render(cx, ui, create, item)?;
                array.set(cx, index as u32, item)?;
            }
            array.upcast()
        }
        Node::True => cx.boolean(true).upcast(),
        Node::Null => cx.null().upcast(),
        Node::Number(n) => cx.number(n).upcast(),
        Node::Element {
            tag,
            props,
            children,
        } => {
            let component = if tag.starts_with(char::is_uppercase) {
                ui.get_value(cx, tag)?
            } else {
                cx.string(tag).upcast()
            };
            let options = JsObject::new(cx);
            for (key, value) in props {
                let value = render(cx, ui, create, value)?;
                options.set(cx, key, value)?;
            }
            let mut args = vec![component, options.upcast()];
            for child in children {
                args.push(render(cx, ui, create, child)?);
            }
            let receiver = cx.undefined();
            create.call(cx, receiver, args)?
        }
    })
}

#[neon::export]
fn approvals_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let ui = cx.argument::<JsObject>(0)?;
    let props = cx.argument::<JsObject>(1)?;
    let create = ui.get::<JsFunction, _, _>(cx, "create")?;
    let organizations = props.get_value(cx, "organizations")?;
    let rows = ui
        .get::<JsFunction, _, _>(cx, "approvalQueue")?
        .call(cx, ui, [organizations])?
        .downcast_or_throw::<JsArray, _>(cx)?;
    let environment = props.get_value(cx, "environment")?;
    let suffix = props.get::<JsString, _, _>(cx, "suffix")?.value(cx);
    let now = ui
        .get::<JsFunction, _, _>(cx, "getServerTimestamp")?
        .call(cx, ui, [])?;
    let href_for = props.get_value(cx, "hrefFor")?;
    let failed = props.get_value(cx, "loadError")?;
    let error = if truthy(cx, failed)? {
        Some(
            props
                .get::<JsFunction, _, _>(cx, "errorMessage")?
                .call(cx, props, [])?,
        )
    } else {
        None
    };
    let mut queue = Vec::new();
    for index in 0..rows.len(cx) {
        let org = rows.get::<JsObject, _, _>(cx, index)?;
        queue.push((org.get_value(cx, "id")?, org.upcast()));
    }
    let page = approvals::page(queue, environment, &suffix, now, href_for, error);
    render(cx, ui, create, page)
}

fn optional<'a>(
    cx: &mut FunctionContext<'a>,
    org: Handle<'a, JsObject>,
    key: &str,
) -> NeonResult<Option<Item<'a>>> {
    let value = org.get_value(cx, key)?;
    Ok(truthy(cx, value)?.then_some(value))
}

fn truthy<'a>(cx: &mut FunctionContext<'a>, value: Item<'a>) -> NeonResult<bool> {
    if let Ok(text) = value.downcast::<JsString, _>(cx) {
        return Ok(text.size_utf16(cx) != 0);
    }
    if let Ok(flag) = value.downcast::<JsBoolean, _>(cx) {
        return Ok(flag.value(cx));
    }
    if value.is_a::<JsUndefined, _>(cx) || value.is_a::<JsNull, _>(cx) {
        return Ok(false);
    }
    let boolean = cx.global::<JsFunction>("Boolean")?;
    Ok(boolean
        .call(cx, boolean, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn approvals_card<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let ui = cx.argument::<JsObject>(0)?;
    let props = cx.argument::<JsObject>(1)?;
    let org = props.get::<JsObject, _, _>(cx, "org")?;
    let create = ui.get::<JsFunction, _, _>(cx, "create")?;
    let suffix = props.get_value(cx, "suffix")?;
    let environment = props.get_value(cx, "environment")?;
    let now = props.get::<JsNumber, _, _>(cx, "now")?.value(cx);
    let kind = org.get_value(cx, "type")?;
    let prefix = cx.string("/organizations/");
    let id = org.get_value(cx, "id")?;
    let href =
        ui.get::<JsFunction, _, _>(cx, "join")?
            .call(cx, ui, [prefix.upcast(), id, suffix])?;
    let name = org.get_value(cx, "name")?;
    let lower_kind = ui
        .get::<JsFunction, _, _>(cx, "lower")?
        .call(cx, ui, [org.upcast()])?;
    let parse = ui.get::<JsFunction, _, _>(cx, "parse")?;
    let iso = org.get_value(cx, "createdAt")?;
    let ms = parse
        .call(cx, ui, [iso])?
        .downcast_or_throw::<JsNumber, _>(cx)?;
    let registered = if ms.value(cx).is_nan() {
        None
    } else {
        Some(
            ui.get::<JsFunction, _, _>(cx, "date")?
                .call(cx, ui, [ms.upcast()])?,
        )
    };
    let iso = org.get_value(cx, "createdAt")?;
    let created = parse
        .call(cx, ui, [iso])?
        .downcast_or_throw::<JsNumber, _>(cx)?
        .value(cx);
    let id = org.get_value(cx, "id")?;
    let action_name = org.get_value(cx, "name")?;
    let count = org.get_value(cx, "memberCount")?;
    let string = cx.global::<JsFunction>("String")?;
    let members = string.call(cx, string, [count])?;
    let card = approvals::card(Card {
        kind,
        href,
        name,
        lower_kind,
        registered,
        created,
        now,
        id,
        action_name,
        environment,
        members: truthy(cx, members)?.then_some(members),
        website: optional(cx, org, "website")?,
        phone: optional(cx, org, "phoneNo")?,
        tax: optional(cx, org, "taxId")?,
    });
    render(cx, ui, create, card)
}
