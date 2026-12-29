use crate::{organizationpage, organizations};
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

fn string_method<'a>(cx: &mut FunctionContext<'a>, name: &str) -> JsResult<'a, JsFunction> {
    cx.global::<JsFunction>("String")?
        .get::<JsObject, _, _>(cx, "prototype")?
        .get(cx, name)
}

fn scalar(cx: &mut FunctionContext, index: usize) -> NeonResult<String> {
    let value = cx.argument::<JsValue>(index)?;
    Ok(super::string(cx, value).unwrap_or_default())
}

#[neon::export]
fn organization_page_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let status = scalar(cx, 0)?;
    let raw = cx.argument::<JsValue>(1)?;
    let search = if let Ok(term) = raw.downcast::<JsString, _>(cx) {
        string_method(cx, "trim")?
            .call(cx, term, [])?
            .downcast_or_throw::<JsString, _>(cx)?
    } else {
        cx.string("")
    };
    let demo = scalar(cx, 2)?;
    let env = scalar(cx, 3)?;
    let keys = cx
        .argument::<JsArray>(4)?
        .to_vec(cx)?
        .into_iter()
        .map(|key| Ok(key.downcast_or_throw::<JsString, _>(cx)?.value(cx)))
        .collect::<NeonResult<Vec<_>>>()?;
    let default = scalar(cx, 5)?;
    let term = String::from_utf16_lossy(&search.to_utf16(cx));
    let navigation = organizationpage::navigation(&status, &term, &demo, &env, &keys, &default);
    let plan = Json(navigation).try_into_js(cx)?;
    let result = cx.empty_object();
    result.set(cx, "navigation", plan)?;
    result.set(cx, "searchTerm", search)?;
    Ok(result)
}

#[neon::export]
fn organization_page_view(cx: &mut FunctionContext) -> NeonResult<Json<organizationpage::View>> {
    let failed = cx.argument::<JsBoolean>(0)?.value(cx);
    let total = if failed {
        0.0
    } else {
        cx.argument::<JsArray>(1)?.len(cx) as f64
    };
    let (pending, matches) = if total == 0.0 {
        (0.0, 0.0)
    } else {
        let counts = cx.argument::<JsObject>(2)?;
        let pending = counts.get::<JsNumber, _, _>(cx, "pending")?.value(cx);
        (pending, cx.argument::<JsArray>(3)?.len(cx) as f64)
    };
    Ok(Json(organizationpage::view(
        failed, total, pending, matches,
    )))
}

fn optional_text<'a>(
    cx: &mut FunctionContext<'a>,
    input: Handle<'a, JsValue>,
    fallback: &str,
) -> JsResult<'a, JsString> {
    if input.is_a::<JsNull, _>(cx) || input.is_a::<JsUndefined, _>(cx) {
        Ok(cx.string(fallback))
    } else {
        input.downcast_or_throw::<JsString, _>(cx)
    }
}

#[neon::export]
fn parse_org_filter<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let value = cx
        .argument_opt(0)
        .unwrap_or_else(|| cx.undefined().upcast());
    let name = optional_text(cx, value, "")?.value(cx);
    Ok(cx.string(organizations::parse_filter(&name)))
}

fn folded_key<'a>(
    cx: &mut FunctionContext<'a>,
    lower: Handle<'a, JsFunction>,
    text: Handle<'a, JsString>,
) -> NeonResult<String> {
    let value = lower
        .call(cx, text, [])?
        .downcast_or_throw::<JsString, _>(cx)?;
    Ok(organizations::directory_key(&value.to_utf16(cx)))
}

fn flag<'a>(
    cx: &mut FunctionContext<'a>,
    boolean: Handle<'a, JsFunction>,
    value: Handle<'a, JsValue>,
) -> NeonResult<bool> {
    if let Ok(flag) = value.downcast::<JsBoolean, _>(cx) {
        return Ok(flag.value(cx));
    }
    let receiver = cx.undefined();
    Ok(boolean
        .call(cx, receiver, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

fn businesses<'a>(
    cx: &mut FunctionContext<'a>,
    rows: Handle<'a, JsArray>,
    lower: Option<Handle<'a, JsFunction>>,
) -> NeonResult<Vec<organizations::Business>> {
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let mut result = Vec::new();
    for index in 0..rows.len(cx) {
        let row = rows.get::<JsObject, _, _>(cx, index)?;
        let name = if let Some(lower) = lower {
            let value = row.get::<JsString, _, _>(cx, "name")?;
            folded_key(cx, lower, value)?
        } else {
            String::new()
        };
        let active = row.get_value(cx, "isActive")?;
        let is_active = flag(cx, boolean, active)?;
        let verified = row.get_value(cx, "isVerified")?;
        result.push(organizations::Business {
            name,
            is_active,
            is_verified: flag(cx, boolean, verified)?,
        });
    }
    Ok(result)
}

#[neon::export]
fn organization_counts(cx: &mut FunctionContext) -> NeonResult<Json<organizations::Counts>> {
    let rows = cx.argument::<JsArray>(0)?;
    Ok(Json(organizations::counts(&businesses(cx, rows, None)?)))
}

#[neon::export]
fn filter_organizations<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let rows = cx.argument::<JsArray>(0)?;
    let options = cx.argument::<JsObject>(1)?;
    let raw = options.get_value(cx, "search")?;
    let text = optional_text(cx, raw, "")?;
    let trimmed = string_method(cx, "trim")?
        .call(cx, text, [])?
        .downcast_or_throw::<JsString, _>(cx)?;
    let lower = string_method(cx, "toLowerCase")?;
    let query = folded_key(cx, lower, trimmed)?;
    let values = businesses(cx, rows, (!query.is_empty()).then_some(lower))?;
    let state = options.get_value(cx, "state")?;
    let filter = optional_text(cx, state, "all")?.value(cx);
    let indices = organizations::matching(&values, &filter, &query);
    let matches = JsArray::new(cx, indices.len());
    for (at, index) in indices.into_iter().enumerate() {
        let org = rows.get_value(cx, index as u32)?;
        matches.set(cx, at as u32, org)?;
    }
    Ok(matches)
}

fn directory_tabs<'a>(
    cx: &mut FunctionContext<'a>,
    nav: Handle<'a, JsObject>,
    counts: Handle<'a, JsObject>,
) -> NeonResult<Vec<organizationpage::DirectoryTab<Handle<'a, JsValue>>>> {
    let source = nav.get::<JsArray, _, _>(cx, "tabs")?;
    (0..source.len(cx))
        .map(|index| {
            let tab = source.get::<JsObject, _, _>(cx, index)?;
            let key = tab.get::<JsString, _, _>(cx, "key")?.value(cx);
            Ok(organizationpage::DirectoryTab {
                count: counts.get_value(cx, key.as_str())?,
                active: tab.get::<JsBoolean, _, _>(cx, "active")?.value(cx),
                suffix: tab.get::<JsString, _, _>(cx, "suffix")?.value(cx),
                label: tab.get_value(cx, "label")?,
                key,
            })
        })
        .collect()
}

fn retained_filter(
    cx: &mut FunctionContext,
    nav: Handle<'_, JsObject>,
    enabled: &str,
    field: &str,
) -> NeonResult<Option<String>> {
    if !nav.get::<JsBoolean, _, _>(cx, enabled)?.value(cx) {
        return Ok(None);
    }
    Ok(Some(nav.get::<JsString, _, _>(cx, field)?.value(cx)))
}

#[neon::export]
fn organization_directory<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let fields = cx.argument::<JsObject>(2)?;
    let nav = fields.get::<JsObject, _, _>(cx, "navigation")?;
    let counts = fields.get::<JsObject, _, _>(cx, "counts")?;
    let error = fields.get_value(cx, "error")?;
    let page = organizationpage::Directory {
        total: counts.get::<JsNumber, _, _>(cx, "all")?.value(cx) as usize,
        pending: counts.get::<JsNumber, _, _>(cx, "pending")?.value(cx) as usize,
        matches: fields.get::<JsNumber, _, _>(cx, "matches")?.value(cx) as usize,
        error: (!error.is_a::<JsNull, _>(cx)).then_some(error),
        environments: fields.get_value(cx, "environments")?,
        hourglass: fields.get_value(cx, "hourglass")?,
        business: fields.get_value(cx, "business")?,
        tabs: directory_tabs(cx, nav, counts)?,
        status: retained_filter(cx, nav, "keepStatus", "activeFilter")?,
        demo: nav.get::<JsBoolean, _, _>(cx, "demo")?.value(cx),
        environment: retained_filter(cx, nav, "keepEnvironment", "environment")?,
        search: fields.get_value(cx, "search")?,
        table: fields.get_value(cx, "table")?,
    };
    organizationpage::directory(page, |tag, props, children| {
        let element = match tag {
            "Text" => return Json(props).try_into_js(cx),
            "Link" => link,
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, element, props, None, children)
    })
}

#[neon::export]
fn organization_table<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let rows = cx.argument::<JsArray>(1)?;
    let mut list = Vec::new();
    for index in 0..rows.len(cx) {
        let row = rows.get::<JsObject, _, _>(cx, index)?;
        list.push(organizationpage::BusinessLine {
            key: row.get_value(cx, "key")?,
            avatar: row.get_value(cx, "avatar")?,
            link: row.get_value(cx, "link")?,
            kind: row.get_value(cx, "kind")?,
            badge: row.get_value(cx, "badge")?,
            members: row.get_value(cx, "members")?,
            created: row.get_value(cx, "created")?,
            actions: row.get_value(cx, "actions")?,
        });
    }
    organizationpage::table(list, |tag, props, key, children| {
        let element = cx.string(tag).upcast();
        super::views::render(cx, create, element, props, key, children)
    })
}

#[neon::export]
fn pending_organizations<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let rows = cx.argument::<JsArray>(0)?;
    let date = cx.argument::<JsFunction>(1)?;
    let values = businesses(cx, rows, None)?;
    let indices = organizations::matching(&values, "pending", "");
    let pending = indices
        .into_iter()
        .map(|index| rows.get_value(cx, index as u32))
        .collect::<NeonResult<Vec<_>>>()?;
    let ordered = organizations::approval_queue(&pending, |row| -> NeonResult<f64> {
        let parse = date.get::<JsFunction, _, _>(cx, "parse")?;
        let source = row
            .downcast_or_throw::<JsObject, _>(cx)?
            .get_value(cx, "createdAt")?;
        Ok(parse
            .call(cx, date, [source])?
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx))
    })?;
    let queue = JsArray::new(cx, ordered.len());
    for (index, row) in ordered.into_iter().enumerate() {
        queue.set(cx, index as u32, row)?;
    }
    Ok(queue)
}

#[neon::export]
fn approval_wait<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let value = cx.argument::<JsValue>(0)?;
    let date = cx.argument::<JsFunction>(2)?;
    let created = date
        .get::<JsFunction, _, _>(cx, "parse")?
        .call(cx, date, [value])?
        .downcast_or_throw::<JsNumber, _>(cx)?
        .value(cx);
    let now = cx.argument::<JsNumber>(1)?.value(cx);
    Ok(cx.string(organizations::waiting_label(created, now)))
}
