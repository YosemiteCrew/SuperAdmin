use super::views::render;
use crate::orgmembers;
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::json;

#[neon::export]
fn organization_members(available: bool, length: f64, count: f64) -> Json<orgmembers::Members> {
    Json(orgmembers::members(available, length, count))
}

#[neon::export]
fn member_uses_code(is_null: bool, is_undefined: bool) -> bool {
    orgmembers::use_role_code(is_null, is_undefined)
}

#[neon::export]
fn member_join_date(invalid: bool) -> Json<orgmembers::JoinDate> {
    Json(orgmembers::join_date(invalid))
}

#[neon::export]
fn organization_avatar_dimension(size: f64, icon: bool) -> f64 {
    orgmembers::avatar_dimension(size, icon).into()
}

struct Roster<'a> {
    create: Handle<'a, JsFunction>,
    link: Handle<'a, JsValue>,
    format: Handle<'a, JsFunction>,
    encode: Handle<'a, JsFunction>,
    concat: Handle<'a, JsFunction>,
    separator: Handle<'a, JsString>,
    since: Handle<'a, JsValue>,
}

impl<'a> Roster<'a> {
    fn item(
        &self,
        cx: &mut FunctionContext<'a>,
        member: Handle<'a, JsObject>,
    ) -> JsResult<'a, JsValue> {
        let this = cx.undefined();
        let id = member.get_value(cx, "userId")?;
        let encoded_id = self
            .encode
            .call(cx, this, [id])?
            .downcast_or_throw::<JsString, _>(cx)?
            .value(cx);
        let user_id = member.get_value(cx, "userId")?;
        let display = member.get_value(cx, "roleDisplay")?;
        let role = if orgmembers::use_role_code(
            display.is_a::<JsNull, _>(cx),
            display.is_a::<JsUndefined, _>(cx),
        ) {
            member.get_value(cx, "roleCode")?
        } else {
            display
        };
        let date = member.get_value(cx, "since")?;
        let joined = self.format.call(cx, this, [date])?;
        let user = member.get_value(cx, "userId")?.to_string(cx)?;
        let code = member.get_value(cx, "roleCode")?;
        let key = self
            .concat
            .call(cx, user, [self.separator.upcast(), code])?;
        orgmembers::Member {
            key,
            encoded_id,
            user_id,
            role,
            prefix: self.since,
            joined,
        }
        .render(|tag, props, key, children| {
            let element = if tag == "Link" {
                self.link
            } else {
                cx.string(tag).upcast()
            };
            render(cx, self.create, element, props, key, children)
        })
    }
}

fn reported_count(cx: &mut FunctionContext) -> NeonResult<f64> {
    let count = cx.argument::<JsValue>(1)?;
    let number = cx.global::<JsFunction>("Number")?;
    let receiver = cx.undefined();
    Ok(number
        .call(cx, receiver, [count])?
        .downcast_or_throw::<JsNumber, _>(cx)?
        .value(cx))
}

#[neon::export]
fn organization_roster<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsValue>(0)?;
    let create = cx.argument::<JsFunction>(2)?;
    let members = if source.is_a::<JsNull, _>(cx) || source.is_a::<JsUndefined, _>(cx) {
        None
    } else {
        Some(source.downcast_or_throw::<JsArray, _>(cx)?)
    };
    let length = members.map_or(0, |array| array.len(cx));
    let count = if members.is_some() && length == 0 {
        reported_count(cx)?
    } else {
        0.0
    };
    let children = match orgmembers::members(members.is_some(), length.into(), count) {
        orgmembers::Members::Unavailable { message } => vec![cx.string(message).upcast()],
        orgmembers::Members::Empty { message, notice } => {
            vec![cx.string(message).upcast(), cx.string(notice).upcast()]
        }
        orgmembers::Members::List { separator, since } => {
            let array = source.downcast_or_throw::<JsArray, _>(cx)?;
            let roster = Roster {
                create,
                link: cx.argument(3)?,
                format: cx.argument(4)?,
                encode: cx.argument(5)?,
                concat: cx.argument(6)?,
                separator: cx.string(separator.to_string()),
                since: cx.string(since).upcast(),
            };
            let rows = JsArray::new(cx, length as usize);
            let reflect = cx.global::<JsObject>("Reflect")?;
            let has = reflect.get::<JsFunction, _, _>(cx, "has")?;
            for index in 0..length {
                let key = cx.number(index);
                let present = has
                    .call(cx, reflect, [array.upcast::<JsValue>(), key.upcast()])?
                    .downcast_or_throw::<JsBoolean, _>(cx)?;
                if present.value(cx) {
                    let member = array.get::<JsObject, _, _>(cx, index)?;
                    let item = roster.item(cx, member)?;
                    rows.set(cx, index, item)?;
                }
            }
            let list = cx.string("ul").upcast();
            return render(
                cx,
                create,
                list,
                json!({"className":"divide-y divide-line"}),
                None,
                vec![rows.upcast()],
            );
        }
    };
    let p = cx.string("p").upcast();
    render(
        cx,
        create,
        p,
        json!({"className":"p-5 text-sm text-ink-3"}),
        None,
        children,
    )
}
