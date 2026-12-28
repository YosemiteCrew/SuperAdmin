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
        |tag, properties, children| draw(cx, create, link, tag, properties, children),
    )
}

fn draw<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    link: Handle<'a, JsValue>,
    tag: &str,
    properties: userpages::Attributes,
    children: Vec<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    let element = if tag == "Link" {
        link
    } else {
        cx.string(tag).upcast()
    };
    super::views::render(cx, create, element, Attributes(properties), None, children)
}

#[neon::export]
fn user_account_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use userpages::profile::{self, Controls, Identity, State};
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let person = cx.argument::<JsObject>(2)?;
    let actions = cx.argument::<JsObject>(3)?;
    let raw = person.get_value(cx, "state")?;
    let Json(state) = Json::<State>::from_js(cx, raw)?;
    let last_seen = person.get_value(cx, "lastSeen")?;
    let phones = person.get_value(cx, "phones")?;
    let person = Identity {
        initials: person.get_value(cx, "initials")?,
        email: person.get_value(cx, "email")?,
        id: person.get_value(cx, "id")?,
        export: person.get_value(cx, "exportData")?,
        emails: person.get_value(cx, "emails")?,
        methods: person.get_value(cx, "methods")?,
        tenants: person.get_value(cx, "tenants")?,
        joined: person.get_value(cx, "joined")?,
        last_seen: (!last_seen.is_a::<JsNull, _>(cx)).then_some(last_seen),
        phones: (!phones.is_a::<JsNull, _>(cx)).then_some(phones),
    };
    let actions = Controls {
        role_hint: actions.get_value(cx, "roleHint")?,
        role: actions.get_value(cx, "role")?,
        status: actions.get_value(cx, "status")?,
        verification: actions.get_value(cx, "verification")?,
        sessions: actions.get_value(cx, "sessions")?,
        factors: actions.get_value(cx, "factors")?,
        reset: actions.get_value(cx, "reset")?,
        activity: actions.get_value(cx, "activity")?,
        delete: actions.get_value(cx, "delete")?,
    };
    profile::page(state, person, actions, |tag, properties, children| {
        draw(cx, create, link, tag, properties, children)
    })
}
