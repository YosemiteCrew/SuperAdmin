use crate::directorysearch::{self, Field, Kind, LIMIT};
use neon::prelude::*;

fn property<'a>(
    cx: &mut FunctionContext<'a>,
    value: Handle<'a, JsValue>,
    key: &str,
) -> JsResult<'a, JsValue> {
    if let Ok(object) = value.downcast::<JsObject, _>(cx) {
        return object.get_value(cx, key);
    }
    if let Ok(function) = value.downcast::<JsFunction, _>(cx) {
        return function.get_value(cx, key);
    }
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        return cx.throw_type_error("Missing directory field");
    }
    let this = cx.undefined();
    cx.global::<JsFunction>("Object")?
        .call(cx, this, [value])?
        .downcast_or_throw::<JsObject, _>(cx)?
        .get_value(cx, key)
}

fn method<'a>(
    cx: &mut FunctionContext<'a>,
    value: Handle<'a, JsValue>,
    key: &str,
    args: &[Handle<'a, JsValue>],
) -> JsResult<'a, JsValue> {
    property(cx, value, key)?
        .downcast_or_throw::<JsFunction, _>(cx)?
        .call(cx, value, args)
}

#[neon::export]
fn directory_lookup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let raw = cx.argument::<JsValue>(0)?;
    let Ok(text) = raw.downcast::<JsString, _>(cx) else {
        return Ok(cx.null().upcast());
    };
    let Some(range) = directorysearch::query_range(&text.to_utf16(cx)) else {
        return Ok(cx.null().upcast());
    };
    let start = cx.number(range.start as f64);
    let end = cx.number(range.end as f64);
    let email = method(cx, raw, "slice", &[start.upcast(), end.upcast()])?;
    let query = cx.empty_object();
    query.set(cx, "email", email)?;
    let request = cx.empty_object();
    request.prop(cx, "tenantId").set(directorysearch::TENANT)?;
    request.prop(cx, "limit").set(LIMIT as f64)?;
    request.set(cx, "query", query)?;
    let plan = cx.empty_object();
    plan.set(cx, "request", request)?;
    let order = cx.empty_array();
    for (i, key) in directorysearch::ORDER.iter().enumerate() {
        let key = cx.string(key);
        order.set(cx, i as u32, key)?;
    }
    plan.set(cx, "order", order)?;
    Ok(plan.upcast())
}

fn email<'a>(cx: &mut FunctionContext<'a>, row: Handle<'a, JsValue>) -> JsResult<'a, JsValue> {
    let emails = property(cx, row, "emails")?;
    property(cx, emails, "0")
}

fn project<'a>(
    cx: &mut FunctionContext<'a>,
    row: Handle<'a, JsValue>,
    kind: Kind,
) -> JsResult<'a, JsObject> {
    let hit = kind.project(|field| match field {
        Field::Id => property(cx, row, "id"),
        Field::Name => property(cx, row, "name"),
        Field::FirstEmail => email(cx, row),
        Field::Href(prefix) => {
            let id = property(cx, row, "id")?;
            let prefix = cx.string(prefix);
            method(cx, prefix.upcast(), "concat", &[id])
        }
    })?;
    let kind = cx.string(hit.kind);
    super::export_row(
        cx,
        vec![
            ("id", hit.id),
            ("kind", kind.upcast()),
            ("title", hit.title),
            ("href", hit.href),
        ],
    )
}

#[neon::export]
fn directory_user_hits<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let users = cx.argument::<JsValue>(0)?;
    let select = JsFunction::new(cx, |mut cx| {
        let row = cx.argument::<JsValue>(0)?;
        let first = email(&mut cx, row)?;
        let this = cx.undefined();
        let present = cx
            .global::<JsFunction>("Boolean")?
            .call(&mut cx, this, [first])?
            .downcast_or_throw::<JsBoolean, _>(&mut cx)?;
        let hits = cx.empty_array();
        if present.value(&mut cx) {
            let hit = project(&mut cx, row, Kind::User)?;
            hits.set(&mut cx, 0, hit)?;
        }
        Ok(hits)
    })?;
    method(cx, users, "flatMap", &[select.upcast()])
}

#[neon::export]
fn directory_organization_hits<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let rows = cx.argument::<JsValue>(0)?;
    let query = cx.argument::<JsValue>(1)?;
    let needle = method(cx, query, "toLowerCase", &[])?;
    let matches = JsFunction::new(cx, |mut cx| {
        let needle = cx.argument::<JsValue>(0)?;
        let row = cx.argument::<JsValue>(1)?;
        let name = property(&mut cx, row, "name")?;
        let lowered = method(&mut cx, name, "toLowerCase", &[])?;
        method(&mut cx, lowered, "includes", &[needle])
    })?;
    let this = cx.undefined();
    let predicate = method(cx, matches.upcast(), "bind", &[this.upcast(), needle])?;
    let filtered = method(cx, rows, "filter", &[predicate])?;
    let zero = cx.number(0);
    let limit = cx.number(LIMIT as f64);
    let selected = method(cx, filtered, "slice", &[zero.upcast(), limit.upcast()])?;
    let hit = JsFunction::new(cx, |mut cx| {
        let row = cx.argument::<JsValue>(0)?;
        project(&mut cx, row, Kind::Organization)
    })?;
    method(cx, selected, "map", &[hit.upcast()])
}
