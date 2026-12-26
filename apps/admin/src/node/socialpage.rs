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
    let entries = socialpage::CALLBACK_ERRORS
        .iter()
        .map(|&(key, text)| (key, cx.string(text).upcast()))
        .collect();
    let messages = super::export_row(cx, entries)?;
    let message = messages.get_value(cx, key)?;
    if message.is_a::<JsUndefined, _>(cx) || message.is_a::<JsNull, _>(cx) {
        append(cx, "The network returned an error: ", key)
    } else {
        Ok(message)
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
