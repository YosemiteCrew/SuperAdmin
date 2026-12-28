use crate::socialpage::{self, Disconnect, Network};
use neon::prelude::*;

type ValueRef<'a> = Handle<'a, JsValue>;

fn object<'a>(
    cx: &mut FunctionContext<'a>,
    value: ValueRef<'a>,
    key: &str,
) -> JsResult<'a, JsObject> {
    if let Ok(obj) = value.downcast::<JsObject, _>(cx) {
        return Ok(obj);
    }
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        let name = value.to_string(cx)?.value(cx);
        return cx.throw_type_error(format!(
            "Cannot read properties of {name} (reading '{key}')"
        ));
    }
    cx.global::<JsFunction>("Object")?.construct(cx, [value])
}

fn query_value<'a>(
    cx: &mut FunctionContext<'a>,
    params: Handle<'a, JsObject>,
    key: &str,
) -> JsResult<'a, JsValue> {
    let raw = params.get_value(cx, key)?;
    let array = cx.global::<JsFunction>("Array")?;
    let is_array = array
        .get::<JsFunction, _, _>(cx, "isArray")?
        .call(cx, array, [raw])?;
    let value = if key == "connected" {
        params.get_value(cx, key)?
    } else {
        raw
    };
    if is_array.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx) {
        object(cx, value, "0")?.get_value(cx, 0)
    } else {
        Ok(value)
    }
}

#[neon::export]
fn social_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let input = cx.argument::<JsValue>(0)?;
    let params = object(cx, input, "error")?;
    let error = query_value(cx, params, "error")?;
    let connected = query_value(cx, params, "connected")?;
    super::export_row(cx, vec![("error", error), ("connected", connected)])
}

fn append<'a>(
    cx: &mut FunctionContext<'a>,
    prefix: &str,
    value: ValueRef<'a>,
) -> JsResult<'a, JsValue> {
    let strings = cx.global::<JsFunction>("String")?;
    let prototype = strings.get::<JsObject, _, _>(cx, "prototype")?;
    let start = cx.string(prefix);
    prototype
        .get::<JsFunction, _, _>(cx, "concat")?
        .call(cx, start, [value])
}

#[neon::export]
fn social_error_message<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let key = cx.argument::<JsValue>(0)?;
    let text = key.to_string(cx)?;
    if let Some(message) = socialpage::callback_message(&text.value(cx)) {
        Ok(cx.string(message).upcast())
    } else {
        append(cx, "The network returned an error: ", key)
    }
}

#[neon::export]
fn social_connected_message<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let network = cx.argument::<JsValue>(0)?;
    let instagram = cx.string("instagram");
    let matched = network.strict_equals(cx, instagram);
    Ok(cx.string(socialpage::connected_message(matched)))
}

#[neon::export]
fn social_load_step(stage: String, present: bool) -> &'static str {
    socialpage::load_step(stage == "config", present)
}

#[neon::export]
fn instagram_card(cx: &mut FunctionContext) -> NeonResult<&'static str> {
    let number = cx.global::<JsFunction>("Number")?;
    let receiver = cx.undefined();
    let mut numeric = |index| {
        let value = cx.argument::<JsValue>(index)?;
        Ok(number
            .call(cx, receiver, [value])?
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx))
    };
    Ok(socialpage::instagram_card(numeric(0)?, numeric(1)?))
}

fn network(cx: &mut FunctionContext) -> NeonResult<Network> {
    match cx.argument::<JsString>(0)?.value(cx).as_str() {
        "tiktok" => Ok(Network::TikTok),
        "instagram" => Ok(Network::Instagram),
        _ => cx.throw_type_error("Unknown network"),
    }
}

fn result<'a>(
    cx: &mut FunctionContext<'a>,
    network: Network,
    outcome: Disconnect,
) -> JsResult<'a, JsObject> {
    let ok = cx.boolean(outcome.audit());
    let message = cx.string(outcome.message(network));
    super::export_row(cx, vec![("ok", ok.upcast()), ("message", message.upcast())])
}

#[neon::export]
fn social_disconnect_start<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let network = network(cx)?;
    let configured = cx.argument::<JsBoolean>(1)?.value(cx);
    match Disconnect::start(configured) {
        None => Ok(cx.null().upcast()),
        Some(outcome) => Ok(result(cx, network, outcome)?.upcast()),
    }
}

fn audit<'a>(cx: &mut FunctionContext<'a>, network: Network) -> JsResult<'a, JsObject> {
    let actor = cx.argument::<JsValue>(2)?;
    let existing = cx.argument::<JsValue>(3)?;
    let mut target = cx.string(network.slug()).upcast();
    let mut label = cx.string(network.name()).upcast();
    if let Ok(row) = existing.downcast::<JsObject, _>(cx) {
        let id = row.get_value(cx, "id")?;
        target = append(cx, &format!("{}:", network.slug()), id)?;
        let handle = row.get_value(cx, "handle")?;
        let receiver = cx.undefined();
        let named = cx
            .global::<JsFunction>("Boolean")?
            .call(cx, receiver, [handle])?;
        if named.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx) {
            label = append(cx, &format!("{} @", network.name()), handle)?;
        }
    }
    let fields = vec![
        ("action", cx.string("social.disconnect").upcast()),
        ("actorId", actor),
        ("targetType", cx.string("social_account").upcast()),
        ("targetId", target),
        ("targetLabel", label),
    ];
    super::export_row(cx, fields)
}

#[neon::export]
fn social_disconnect_finish<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let network = network(cx)?;
    let outcome = Disconnect::finish(cx.argument::<JsBoolean>(1)?.value(cx));
    let event = if outcome.audit() {
        audit(cx, network)?.upcast()
    } else {
        cx.null().upcast()
    };
    let path = cx.string("/social");
    let answer = result(cx, network, outcome)?;
    super::export_row(
        cx,
        vec![
            ("event", event),
            ("path", path.upcast()),
            ("result", answer.upcast()),
        ],
    )
}

#[neon::export]
fn social_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use socialpage::Child;
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let error = cx.argument::<JsValue>(2)?;
    let connected = cx.argument::<JsValue>(3)?;
    let tiktok = cx.argument::<JsValue>(4)?;
    let instagram = cx.argument::<JsValue>(5)?;
    socialpage::page(
        (!error.is_a::<JsNull, _>(cx)).then_some(error),
        (!connected.is_a::<JsNull, _>(cx)).then_some(connected),
        tiktok,
        instagram,
        |tag, props, children| {
            let component = if tag == "Link" {
                link
            } else {
                cx.string(tag).upcast()
            };
            let attrs = cx.empty_object();
            for &(key, value) in props {
                let text = cx.string(value);
                attrs.set(cx, key, text)?;
            }
            let mut args = vec![component, attrs.upcast()];
            args.extend(children.into_iter().map(|child| match child {
                Child::Empty => cx.null().upcast(),
                Child::Text(s) => cx.string(s).upcast(),
                Child::Element(value) => value,
            }));
            let receiver = cx.undefined();
            create.call(cx, receiver, args)
        },
    )
}
