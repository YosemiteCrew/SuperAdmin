use crate::orgnotes::{self, Kind, Query, Window};
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

type Item<'a> = Handle<'a, JsValue>;

fn build<'a>(cx: &mut FunctionContext<'a>, query: Query<Item<'a>>) -> JsResult<'a, JsValue> {
    match query {
        Query::Input(value) => Ok(value),
        Query::Fixed(value) => Ok(Json(value).try_into_js(cx)?.upcast()),
        Query::Object(fields) => {
            let mut props = Vec::with_capacity(fields.len());
            for (key, value) in fields {
                props.push((key, build(cx, value)?));
            }
            Ok(super::export_row(cx, props)?.upcast())
        }
    }
}

fn present(cx: &mut FunctionContext) -> NeonResult<bool> {
    let value = cx.argument::<JsValue>(1)?;
    let boolean = cx.global::<JsFunction>("Boolean")?;
    Ok(boolean
        .call(cx, boolean, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn org_notes_lookup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let org = cx.argument::<JsValue>(0)?;
    build(cx, orgnotes::lookup(org))
}

#[neon::export]
fn org_notes_check<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let org = cx.argument::<JsValue>(0)?;
    match orgnotes::check(org, present(cx)?) {
        Some(query) => build(cx, query),
        None => Ok(cx.null().upcast()),
    }
}

#[neon::export]
fn org_notes_legacy_key<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let Some(prefix) = orgnotes::legacy_prefix(present(cx)?) else {
        return Ok(cx.null().upcast());
    };
    let org = cx.argument::<JsValue>(0)?;
    let string = cx.global::<JsFunction>("String")?;
    let proto = string.get::<JsObject, _, _>(cx, "prototype")?;
    let prefix = cx.string(prefix);
    proto
        .get::<JsFunction, _, _>(cx, "concat")?
        .call(cx, prefix, [org])
}

fn is_note(mut cx: FunctionContext) -> JsResult<JsBoolean> {
    let value = cx.argument::<JsValue>(0)?;
    let Ok(note) = value.downcast::<JsObject, _>(&mut cx) else {
        return Ok(cx.boolean(false));
    };
    if value.is_a::<JsFunction, _>(&mut cx) {
        return Ok(cx.boolean(false));
    }
    let valid = orgnotes::valid(|key, kind| {
        let field = note.get_value(&mut cx, key)?;
        NeonResult::Ok(match kind {
            Kind::Text => field.is_a::<JsString, _>(&mut cx),
            Kind::Number => field.is_a::<JsNumber, _>(&mut cx),
        })
    })?;
    Ok(cx.boolean(valid))
}

fn import_row(mut cx: FunctionContext) -> JsResult<JsObject> {
    let context = cx.this::<JsObject>()?;
    let note = cx.argument::<JsObject>(0)?;
    let org = context.get_value(&mut cx, "orgId")?;
    let copy = context.get::<JsFunction, _, _>(&mut cx, "copy")?;
    let data = copy
        .call(&mut cx, context, [note.upcast()])?
        .downcast_or_throw::<JsObject, _>(&mut cx)?;
    let date = cx.global::<JsFunction>("Date")?;
    let at = note.get_value(&mut cx, "at")?;
    let timestamp = date.construct(&mut cx, [at])?;
    let object = cx.global::<JsFunction>("Object")?;
    let define = object.get::<JsFunction, _, _>(&mut cx, "defineProperty")?;
    let yes = cx.boolean(true).upcast();
    for (key, value) in [("orgId", org), ("at", timestamp.upcast())] {
        let field = cx.string(key);
        let descriptor = super::export_row(
            &mut cx,
            vec![
                ("value", value),
                ("writable", yes),
                ("enumerable", yes),
                ("configurable", yes),
            ],
        )?;
        define.call(
            &mut cx,
            object,
            [data.upcast(), field.upcast(), descriptor.upcast()],
        )?;
    }
    Ok(data)
}

#[neon::export]
fn org_notes_legacy<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let raw = cx.argument::<JsValue>(0)?;
    let array = cx.global::<JsFunction>("Array")?;
    let is_array = array
        .get::<JsFunction, _, _>(cx, "isArray")?
        .call(cx, array, [raw])?;
    if !is_array.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx) {
        return Ok(JsArray::new(cx, 0).upcast());
    }
    let raw = raw.downcast_or_throw::<JsObject, _>(cx)?;
    let predicate = JsFunction::new(cx, is_note)?;
    raw.get::<JsFunction, _, _>(cx, "filter")?
        .call(cx, raw, [predicate.upcast()])
}

#[neon::export]
fn org_notes_nonempty(length: f64) -> bool {
    orgnotes::nonempty(length)
}

#[neon::export]
fn org_notes_batch<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let org = cx.argument::<JsValue>(0)?;
    let notes = cx.argument::<JsObject>(1)?;
    let copy = cx.argument::<JsValue>(2)?;
    let context = super::export_row(cx, vec![("orgId", org), ("copy", copy)])?;
    let row = JsFunction::new(cx, import_row)?;
    let data = notes.get::<JsFunction, _, _>(cx, "map")?.call(
        cx,
        notes,
        [row.upcast(), context.upcast()],
    )?;
    build(cx, orgnotes::batch(data))
}

#[neon::export]
fn org_notes_mark<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let org = cx.argument::<JsValue>(0)?;
    build(cx, orgnotes::mark(org))
}

fn window<'a>(cx: &mut FunctionContext<'a>, window: Window) -> JsResult<'a, JsValue> {
    let org = cx.argument::<JsValue>(0)?;
    let limit = cx.argument::<JsValue>(1)?;
    build(cx, orgnotes::window(org, limit, window))
}

#[neon::export]
fn org_notes_recent<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    window(cx, Window::Recent)
}

#[neon::export]
fn org_notes_stale<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    window(cx, Window::Stale)
}

fn object<'a>(cx: &mut FunctionContext<'a>, value: Item<'a>) -> JsResult<'a, JsObject> {
    match value.downcast::<JsObject, _>(cx) {
        Ok(row) => Ok(row),
        Err(_) => cx.global::<JsFunction>("Object")?.construct(cx, [value]),
    }
}

#[neon::export]
fn org_notes_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let value = cx.argument::<JsValue>(0)?;
    let receiver = cx.undefined();
    let id = cx.argument::<JsFunction>(1)?.call(cx, receiver, [value])?;
    let row = object(cx, value)?;
    let time = cx.argument::<JsFunction>(2)?;
    let fields = orgnotes::project(id, |key| {
        let value = row.get_value(cx, key)?;
        if key == "at" {
            time.call(cx, receiver, [value])
        } else {
            Ok(value)
        }
    })?;
    super::export_row(cx, fields)
}

#[neon::export]
fn org_notes_create<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let input = object(cx, value)?;
    let generate = cx.argument::<JsFunction>(1)?;
    let trim = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let query = orgnotes::create(|key| match key {
        "id" => generate.call(cx, receiver, []),
        "content" => trim.call(cx, receiver, []),
        "at" => Ok(cx.global::<JsFunction>("Date")?.construct(cx, [])?.upcast()),
        _ => input.get_value(cx, key),
    })?;
    build(cx, query)
}

#[neon::export]
fn org_notes_delete<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let rows = cx.argument::<JsObject>(0)?;
    let id = cx.argument::<JsValue>(1)?;
    let ids = rows
        .get::<JsFunction, _, _>(cx, "map")?
        .call(cx, rows, [id])?;
    build(cx, orgnotes::deletion(ids))
}
