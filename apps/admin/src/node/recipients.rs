use super::{export_row, string};
use crate::recipients::{self, Directory, Emails};
use neon::prelude::*;

#[neon::export]
fn recipients_use_roles(cx: &mut FunctionContext) -> NeonResult<bool> {
    let audience = cx.argument::<JsValue>(0)?;
    Ok(recipients::directory(string(cx, audience).as_deref()) == Directory::Roles)
}

#[neon::export]
fn recipients_require_roles<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsUndefined> {
    let status = cx.argument::<JsValue>(0)?;
    if let Err(message) = recipients::require_role_list(string(cx, status).as_deref()) {
        return cx.throw_error(message);
    }
    Ok(cx.undefined())
}

#[neon::export]
fn recipients_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let tenant = cx.argument::<JsValue>(0)?;
    let token = cx.argument_opt(1);
    let present = match token {
        Some(value) => truthy(cx, value)?,
        None => false,
    };
    let Some(page) = recipients::page(tenant, token, |_| present) else {
        return Ok(cx.null().upcast());
    };
    let limit = cx.number(page.limit);
    let token = page.token.unwrap_or_else(|| cx.undefined().upcast());
    Ok(export_row(
        cx,
        vec![
            ("tenantId", page.tenant),
            ("limit", limit.upcast()),
            ("paginationToken", token),
        ],
    )?
    .upcast())
}

#[neon::export]
fn recipients_first_email<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let audience = cx.argument::<JsValue>(0)?;
    let source = recipients::directory(string(cx, audience).as_deref());
    let read = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    let value = recipients::first_email(
        source,
        |index| {
            let index = cx.number(index as f64);
            let value = read.call(cx, this, [index.upcast()])?;
            let present = if source == Directory::Users {
                truthy(cx, value)?
            } else {
                false
            };
            Ok::<_, neon::result::Throw>((value, present))
        },
        |(_, present)| *present,
    )?;
    Ok(value.map_or_else(|| cx.undefined().upcast(), |(v, _)| v))
}

fn truthy<'a>(cx: &mut FunctionContext<'a>, value: Handle<'a, JsValue>) -> NeonResult<bool> {
    if let Ok(s) = value.downcast::<JsString, _>(cx) {
        return Ok(s.size_utf16(cx) != 0);
    }
    let this = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn recipients_unique<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let values = cx.argument::<JsArray>(0)?;
    let mut emails = Emails::default();
    let mut others: Vec<Handle<JsValue>> = Vec::new();
    let output = JsArray::new(cx, 0);
    let mut next = 0u32;
    for i in 0..values.len(cx) {
        let value = values.get::<JsValue, _, _>(cx, i)?;
        let include = if let Ok(s) = value.downcast::<JsString, _>(cx) {
            emails.include(s.to_utf16(cx))
        } else if truthy(cx, value)? && !others.iter().any(|prior| prior.strict_equals(cx, value)) {
            others.push(value);
            true
        } else {
            false
        };
        if include {
            output.set(cx, next, value)?;
            next += 1;
        }
    }
    Ok(output)
}

#[neon::export]
fn recipients_start_sync<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let configured = cx.argument::<JsBoolean>(0)?.value(cx);
    let (key, value) = match recipients::start_sync(configured) {
        Ok(audience) => ("audience", audience),
        Err(message) => ("error", message),
    };
    let value = cx.string(value);
    export_row(cx, vec![(key, value.upcast())])
}

#[neon::export]
fn recipients_check_contacts<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let count = cx.argument::<JsValue>(0)?;
    match recipients::check_contacts(super::number(cx, count)) {
        Ok(()) => Ok(cx.null().upcast()),
        Err(message) => {
            let error = cx.string(message);
            Ok(export_row(cx, vec![("error", error.upcast())])?.upcast())
        }
    }
}

#[neon::export]
fn recipients_complete<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let actor = cx.argument::<JsValue>(0)?;
    let synced = cx.argument::<JsNumber>(1)?;
    let failed = cx.argument::<JsNumber>(2)?;
    let plan = recipients::complete(actor, synced, failed, |n| {
        n.to_string(cx).map(|s| s.value(cx))
    })?;
    let action = cx.string(plan.action);
    let kind = cx.string(plan.target_type);
    let id = cx.string(plan.target_id);
    let label = cx.string(plan.label);
    let audit = export_row(
        cx,
        vec![
            ("action", action.upcast()),
            ("actorId", plan.actor),
            ("targetType", kind.upcast()),
            ("targetId", id.upcast()),
            ("targetLabel", label.upcast()),
        ],
    )?;
    let path = cx.string(plan.path);
    let result = export_row(
        cx,
        vec![
            ("synced", plan.synced.upcast()),
            ("failed", plan.failed.upcast()),
        ],
    )?;
    export_row(
        cx,
        vec![
            ("audit", audit.upcast()),
            ("path", path.upcast()),
            ("result", result.upcast()),
        ],
    )
}
