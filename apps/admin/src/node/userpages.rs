use crate::userpages;
use neon::prelude::*;
use neon::types::extract::{Json, TryFromJs};

#[neon::export]
fn user_directory(search: bool, cursor: bool, filtered: bool) -> Json<userpages::Directory> {
    Json(userpages::directory(search, cursor, filtered))
}

#[neon::export]
fn user_row_display(id_units: f64, signed_in: bool) -> Json<userpages::Row> {
    Json(userpages::row(id_units, signed_in))
}

#[neon::export]
fn user_detail_display(account: Json<userpages::Account>) -> Json<userpages::Detail> {
    Json(userpages::detail(account.0))
}

fn parameter(cx: &mut FunctionContext, index: usize) -> NeonResult<String> {
    let value = cx.argument::<JsValue>(index)?;
    if value.is_a::<JsUndefined, _>(cx) || value.is_a::<JsNull, _>(cx) {
        return Ok(String::new());
    }
    let text = value.downcast_or_throw::<JsString, _>(cx)?;
    Ok(String::from_utf16_lossy(&text.to_utf16(cx)))
}

#[neon::export]
fn user_directory_links(cx: &mut FunctionContext) -> NeonResult<Json<userpages::Links>> {
    let search = parameter(cx, 0)?;
    let cursor = parameter(cx, 1)?;
    let filter = parameter(cx, 2)?;
    let next = parameter(cx, 3)?;
    Ok(Json(userpages::links(&search, &cursor, &filter, &next)))
}

struct Attributes(Vec<(&'static str, serde_json::Value)>);

impl serde::Serialize for Attributes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(key, value)| (*key, value)))
    }
}

#[neon::export]
fn user_list_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let raw = cx.argument::<JsValue>(2)?;
    let Json(options) = Json::<userpages::ListOptions>::from_js(cx, raw)?;
    let export = cx.argument::<JsValue>(3)?;
    let search = cx.argument::<JsValue>(4)?;
    let contents = cx.argument::<JsValue>(5)?;
    userpages::list_page(
        options,
        export,
        search,
        contents,
        |tag, properties, children| {
            let element = if tag == "Link" {
                link
            } else {
                cx.string(tag).upcast()
            };
            super::views::render(cx, create, element, Attributes(properties), None, children)
        },
    )
}
