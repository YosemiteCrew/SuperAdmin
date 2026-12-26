use crate::adminpage::{self, Child};
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

type ValueRef<'a> = Handle<'a, JsValue>;

fn property<'a>(
    cx: &mut FunctionContext<'a>,
    value: ValueRef<'a>,
    key: &str,
) -> JsResult<'a, JsValue> {
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        let name = if value.is_a::<JsNull, _>(cx) {
            "null"
        } else {
            "undefined"
        };
        return cx.throw_type_error(format!(
            "Cannot read properties of {name} (reading '{key}')"
        ));
    }
    let object = match value.downcast::<JsObject, _>(cx) {
        Ok(object) => object,
        Err(_) => cx.global::<JsFunction>("Object")?.construct(cx, [value])?,
    };
    object.get_value(cx, key)
}

#[neon::export]
fn admin_holder_ids<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let result = cx.argument::<JsValue>(0)?;
    let status = property(cx, result, "status")?;
    let ok = cx.string("OK");
    if status.strict_equals(cx, ok) {
        property(cx, result, "users")
    } else {
        Ok(cx.empty_array().upcast())
    }
}

fn settled<'a>(
    cx: &mut FunctionContext<'a>,
    results: Handle<'a, JsArray>,
    index: u32,
) -> NeonResult<Option<ValueRef<'a>>> {
    let result = results.get::<JsObject, _, _>(cx, index)?;
    let status = result.get_value(cx, "status")?;
    let fulfilled = cx.string("fulfilled");
    if status.strict_equals(cx, fulfilled) {
        Ok(Some(result.get_value(cx, "value")?))
    } else {
        Ok(None)
    }
}

fn display_name<'a>(cx: &mut FunctionContext<'a>, meta: ValueRef<'a>) -> JsResult<'a, JsValue> {
    let parts = JsArray::new(cx, 2);
    for (index, key) in [(0, "firstName"), (1, "lastName")] {
        let part = if property(cx, meta, key)?.is_a::<JsString, _>(cx) {
            property(cx, meta, key)?
        } else {
            cx.string("").upcast()
        };
        parts.set(cx, index, part)?;
    }
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let present = parts
        .get::<JsFunction, _, _>(cx, "filter")?
        .call(cx, parts, [boolean.upcast()])?
        .downcast_or_throw::<JsObject, _>(cx)?;
    let space = cx.string(" ");
    present
        .get::<JsFunction, _, _>(cx, "join")?
        .call(cx, present, [space.upcast()])
}

fn enrolled<'a>(cx: &mut FunctionContext<'a>, devices: ValueRef<'a>) -> JsResult<'a, JsValue> {
    let some = property(cx, devices, "some")?;
    let Ok(some) = some.downcast::<JsFunction, _>(cx) else {
        return cx.throw_type_error("devices.some is not a function");
    };
    let verified = JsFunction::new(cx, |mut cx| {
        let device = cx.argument::<JsValue>(0)?;
        property(&mut cx, device, "verified")
    })?;
    some.call(cx, devices, [verified.upcast()])
}

#[neon::export]
fn admin_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    let caller = cx.argument::<JsValue>(1)?;
    let total = cx.argument::<JsNumber>(2)?.value(cx);
    let results = cx.argument::<JsArray>(3)?;
    let bootstrap = cx.argument::<JsFunction>(4)?;
    let Some(user) = settled(cx, results, 0)? else {
        return Ok(cx.null().upcast());
    };
    let receiver = cx.undefined();
    let exists = cx
        .global::<JsFunction>("Boolean")?
        .call(cx, receiver, [user])?;
    if !exists.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx) {
        return Ok(cx.null().upcast());
    }
    let meta = match settled(cx, results, 1)? {
        Some(value) => property(cx, value, "metadata")?,
        None => cx.empty_object().upcast(),
    };
    let devices = match settled(cx, results, 2)? {
        Some(value) => property(cx, value, "devices")?,
        None => cx.empty_array().upcast(),
    };
    let emails = property(cx, user, "emails")?;
    let mut email = property(cx, emails, "0")?;
    if email.is_a::<JsNull, _>(cx) || email.is_a::<JsUndefined, _>(cx) {
        email = cx.string("").upcast();
    }
    let name = display_name(cx, meta)?;
    let last = if property(cx, meta, "lastSignInAt")?.is_a::<JsNumber, _>(cx) {
        property(cx, meta, "lastSignInAt")?
    } else {
        cx.null().upcast()
    };
    let disabled = property(cx, meta, "disabledAt")?.is_a::<JsNumber, _>(cx);
    let totp = enrolled(cx, devices)?;
    let protected = bootstrap.call(cx, receiver, [user])?;
    let is_self = id.strict_equals(cx, caller);
    let fields = vec![
        ("id", id),
        ("email", email),
        ("displayName", name),
        ("lastSignInAt", last),
        ("disabled", cx.boolean(disabled).upcast()),
        ("totpEnrolled", totp),
        ("isBootstrap", protected),
        ("isSelf", cx.boolean(is_self).upcast()),
        (
            "isLastAdmin",
            cx.boolean(adminpage::last_admin(total)).upcast(),
        ),
    ];
    Ok(super::export_row(cx, fields)?.upcast())
}

fn priority<'a>(cx: &mut FunctionContext<'a>, row: Handle<'a, JsObject>) -> NeonResult<u8> {
    let own = row.get::<JsBoolean, _, _>(cx, "isSelf")?.value(cx);
    let protected = row.get::<JsBoolean, _, _>(cx, "isBootstrap")?.value(cx);
    Ok(adminpage::priority(own, protected))
}

fn sorted_rows<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let input = cx.argument::<JsArray>(0)?;
    let compare = cx.argument::<JsFunction>(1)?.root(cx);
    let rows = cx.empty_array();
    for row in input.to_vec(cx)? {
        if !row.is_a::<JsNull, _>(cx) {
            let index = rows.len(cx);
            rows.set(cx, index, row)?;
        }
    }
    let comparator = JsFunction::new(cx, move |mut cx| {
        let a = cx.argument::<JsObject>(0)?;
        let b = cx.argument::<JsObject>(1)?;
        let order = i32::from(priority(&mut cx, a)?) - i32::from(priority(&mut cx, b)?);
        if order != 0 {
            return Ok(cx.number(order.signum()).upcast());
        }
        let receiver = cx.undefined();
        compare
            .to_inner(&mut cx)
            .call(&mut cx, receiver, [a.upcast(), b.upcast()])
    })?;
    rows.get::<JsFunction, _, _>(cx, "sort")?
        .call(cx, rows, [comparator.upcast()])?;
    Ok(rows)
}

#[neon::export]
fn admin_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let rows = sorted_rows(cx)?;
    let create = cx.argument::<JsFunction>(2)?;
    let link = cx.argument::<JsValue>(3)?;
    let icon = cx.argument::<JsValue>(4)?;
    let table = cx.argument::<JsValue>(5)?;
    let receiver = cx.undefined();
    adminpage::page(rows.len(cx), |tag, props, children| {
        let component = match tag {
            "Link" => link,
            "IoPersonAddOutline" => icon,
            "AdminsTable" => table,
            _ => cx.string(tag).upcast(),
        };
        let props = Json(props)
            .try_into_js(cx)?
            .downcast_or_throw::<JsObject, _>(cx)?;
        if tag == "AdminsTable" {
            props.set(cx, "rows", rows)?;
        }
        let mut args = vec![component, props.upcast()];
        args.extend(children.into_iter().map(|child| match child {
            Child::Element(value) => value,
            Child::Text(text) => cx.string(text).upcast(),
        }));
        create.call(cx, receiver, args)
    })
}
