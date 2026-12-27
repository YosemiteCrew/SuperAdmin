use super::query::{build, present};
use crate::{ledger, query::Boundary};
use neon::prelude::*;

fn category_names(cx: &mut FunctionContext) -> NeonResult<Vec<String>> {
    let keys = cx.argument::<JsArray>(2)?;
    (0..keys.len(cx))
        .map(|i| Ok(keys.get::<JsString, _, _>(cx, i)?.value(cx)))
        .collect()
}

fn state<'a>(
    cx: &mut FunctionContext<'a>,
    states: Handle<'a, JsObject>,
    id: Handle<'a, JsValue>,
    categories: &[String],
) -> JsResult<'a, JsObject> {
    let value = states
        .get::<JsFunction, _, _>(cx, "get")?
        .call(cx, states, [id])?;
    if !value.is_a::<JsUndefined, _>(cx) && !value.is_a::<JsNull, _>(cx) {
        return value.downcast_or_throw(cx);
    }
    let unset = cx.string(ledger::UNSET).upcast();
    let fields = categories
        .iter()
        .map(|name| (name.as_str(), unset))
        .collect();
    super::export_row(cx, fields)
}

#[neon::export]
fn ledger_subject<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsObject>(0)?;
    let states = cx.argument::<JsObject>(1)?;
    let categories = category_names(cx)?;
    let mut fields = ledger::project(ledger::SUBJECT, |key| row.get_value(cx, key))?;
    let id = row.get_value(cx, "id")?;
    fields.push(("state", state(cx, states, id, &categories)?.upcast()));
    super::export_row(cx, fields)
}

#[neon::export]
fn ledger_history_entry<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsObject>(0)?;
    let fields = ledger::project(ledger::HISTORY, |key| row.get_value(cx, key))?;
    super::export_row(cx, fields)
}

#[neon::export]
fn ledger_states(cx: &mut FunctionContext) -> NeonResult<()> {
    let events = cx.argument::<JsArray>(0)?;
    let states = cx.argument::<JsObject>(1)?;
    let categories = category_names(cx)?;
    let set = states.get::<JsFunction, _, _>(cx, "set")?;
    let boolean = cx.global::<JsFunction>("Boolean")?;
    for index in 0..events.len(cx) {
        let event = events.get::<JsObject, _, _>(cx, index)?;
        let id = event.get_value(cx, "subjectId")?;
        let current = state(cx, states, id, &categories)?;
        let category = event.get_value(cx, "category")?;
        let category = super::string(cx, category);
        let update = ledger::decision(&categories, category.as_deref(), || {
            let key = event.get_value(cx, "category")?;
            let granted = event.get_value(cx, "granted")?;
            let flag = match granted.downcast::<JsBoolean, _>(cx) {
                Ok(value) => value.value(cx),
                Err(_) => boolean
                    .call(cx, boolean, [granted])?
                    .downcast_or_throw::<JsBoolean, _>(cx)?
                    .value(cx),
            };
            NeonResult::Ok((key, flag))
        })?;
        if let Some((key, label)) = update {
            let value = cx.string(label);
            current.set(cx, key, value)?;
        }
        let id = event.get_value(cx, "subjectId")?;
        set.call(cx, states, [id, current.upcast()])?;
    }
    Ok(())
}

#[neon::export]
fn ledger_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let term = cx.argument::<JsValue>(0)?;
    let search = present(cx, term)?.then_some(term);
    let cursor = cx.argument::<JsValue>(1)?;
    let edge = if cursor.is_a::<JsUndefined, _>(cx) {
        None
    } else {
        let cursor = cursor.downcast_or_throw::<JsObject, _>(cx)?;
        let at = cursor.get_value(cx, "updatedAt")?;
        Some(Boundary {
            before: at,
            at,
            id: cursor.get_value(cx, "id")?,
        })
    };
    build(cx, ledger::subjects(search, edge))
}

#[neon::export]
fn ledger_lookup<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    build(cx, ledger::subject(id))
}

#[neon::export]
fn ledger_history<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    build(cx, ledger::history(id))
}

#[neon::export]
fn ledger_latest<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let ids = cx.argument::<JsArray>(0)?;
    build(cx, ledger::latest(ids.upcast()))
}

#[neon::export]
fn ledger_decisions<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let values = cx.argument::<JsArray>(0)?.to_vec(cx)?;
    let sequences = values.into_iter().map(|value| {
        (!value.is_a::<JsNull, _>(cx) && !value.is_a::<JsUndefined, _>(cx)).then_some(value)
    });
    let query = ledger::decisions(sequences);
    build(cx, query)
}
