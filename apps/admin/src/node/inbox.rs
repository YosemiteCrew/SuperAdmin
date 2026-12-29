use super::{
    property,
    query::{build, present},
};
use crate::inbox::{self, Source};
use neon::prelude::*;

fn selected<'a>(
    cx: &mut FunctionContext<'a>,
    params: Handle<'a, JsObject>,
    name: &str,
) -> NeonResult<Option<Handle<'a, JsValue>>> {
    let first = params.get_value(cx, name)?;
    if present(cx, first)? {
        Ok(Some(params.get_value(cx, name)?))
    } else {
        Ok(None)
    }
}

#[neon::export]
fn inbox_plan<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let params = cx.argument::<JsObject>(0)?;
    let status = selected(cx, params, "status")?;
    let cursor = selected(cx, params, "cursor")?;
    build(cx, inbox::plan(status, cursor))
}

#[neon::export]
fn inbox_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let filter = cx.argument::<JsObject>(0)?;
    let row = cx.argument::<JsValue>(1)?;
    let params = cx.argument::<JsObject>(2)?;
    let edge = if !present(cx, row)? {
        None
    } else {
        Some(inbox::Boundary {
            before: property(cx, row, "createdAt")?,
            at: property(cx, row, "createdAt")?,
            id: params.get_value(cx, "cursor")?,
        })
    };
    build(cx, inbox::page_query(filter.upcast(), edge))
}

#[neon::export]
fn inbox_email<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    build(cx, inbox::email(id))
}

#[neon::export]
fn inbox_groups<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    build(cx, inbox::group_counts())
}

#[neon::export]
fn inbox_cursor<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx
        .argument_opt(0)
        .unwrap_or_else(|| cx.undefined().upcast());
    if let Ok(cursor) = value.downcast::<JsString, _>(cx)
        && cursor.size_utf16(cx) > 0
    {
        return Ok(value);
    }
    Ok(cx.undefined().upcast())
}

#[neon::export]
fn inbox_take() -> f64 {
    inbox::TAKE as f64
}

#[neon::export]
fn inbox_fallback(rows: f64, resolved: bool) -> bool {
    inbox::fallback(rows as usize, resolved)
}

fn statuses(cx: &mut FunctionContext, names: Handle<JsArray>) -> NeonResult<Vec<String>> {
    (0..names.len(cx))
        .map(|i| Ok(names.get::<JsString, _, _>(cx, i)?.value(cx)))
        .collect()
}

fn status<'a>(
    cx: &mut FunctionContext<'a>,
    row: Handle<'a, JsValue>,
    names: &[String],
) -> NeonResult<Option<usize>> {
    let value = property(cx, row, "status")?;
    Ok(value
        .downcast::<JsString, _>(cx)
        .ok()
        .and_then(|s| inbox::status_index(names, &s.value(cx))))
}

fn request<'a>(cx: &mut FunctionContext<'a>, names: &[String]) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsValue>(0)?;
    let mut fields = Vec::with_capacity(inbox::FIELDS.len());
    for (key, source) in inbox::FIELDS {
        let value = match source {
            Source::Request => property(cx, row, key)?,
            Source::Lead => {
                let lead = property(cx, row, "lead")?;
                property(cx, lead, key)?
            }
            Source::Status if status(cx, row, names)?.is_some() => property(cx, row, key)?,
            Source::Status => cx.string("new").upcast(),
        };
        fields.push((key, value));
    }
    super::export_row(cx, fields)
}

#[neon::export]
fn inbox_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let rows = cx.argument::<JsObject>(0)?;
    let keys = cx.argument::<JsArray>(1)?;
    let names = statuses(cx, keys)?;
    let length = rows.get::<JsNumber, _, _>(cx, "length")?.value(cx);
    let end = inbox::page_end(length as usize);
    let page = if let Some(limit) = end {
        let slice = rows.get::<JsFunction, _, _>(cx, "slice")?;
        let start = cx.number(0);
        let stop = cx.number(limit as f64);
        slice
            .call(cx, rows, [start.upcast(), stop.upcast()])?
            .downcast_or_throw::<JsObject, _>(cx)?
    } else {
        rows
    };
    let map = page.get::<JsFunction, _, _>(cx, "map")?;
    let project = JsFunction::new(cx, move |mut cx| request(&mut cx, &names))?;
    let requests = map.call(cx, page, [project.upcast()])?;
    let cursor = if end.is_some() {
        let length = page.get::<JsNumber, _, _>(cx, "length")?.value(cx);
        let last = cx.number(length - 1.0);
        let row = page.get_value(cx, last)?;
        property(cx, row, "id")?
    } else {
        cx.null().upcast()
    };
    super::export_row(cx, vec![("requests", requests), ("nextCursor", cursor)])
}

#[neon::export]
fn inbox_counts<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let rows = cx.argument::<JsArray>(0)?;
    let keys = cx.argument::<JsArray>(1)?;
    let names = statuses(cx, keys)?;
    let mut groups = Vec::new();
    for i in 0..rows.len(cx) {
        let row = rows.get_value(cx, i)?;
        if status(cx, row, &names)?.is_some()
            && let Some(index) = status(cx, row, &names)?
        {
            let counts = property(cx, row, "_count")?;
            let count = property(cx, counts, "_all")?;
            groups.push((index, count));
        }
    }
    let totals = inbox::counts(names.len(), cx.number(0).upcast(), groups);
    super::export_row(cx, names.iter().map(String::as_str).zip(totals).collect())
}
