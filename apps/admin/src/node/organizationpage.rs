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
