use super::export_row;
use crate::invitations::{self, Change, Conversion, Fields, Input, Kind, Term, UpdateInput};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn invitation_policy() -> Json<invitations::Policy> {
    Json(invitations::POLICY)
}

#[neon::export]
fn invitation_query(stale: bool) -> Json<invitations::Query> {
    Json(invitations::query(stale))
}

#[neon::export]
fn invitation_has_rows(count: f64) -> bool {
    invitations::has_rows(count)
}

#[neon::export]
fn invitation_is_legacy(cx: &mut FunctionContext) -> NeonResult<bool> {
    let value = cx.argument::<JsValue>(0)?;
    let Ok(row) = value.downcast::<JsObject, _>(cx) else {
        return Ok(false);
    };
    if value.is_a::<JsFunction, _>(cx) {
        return Ok(false);
    }
    invitations::valid_legacy(|key, kind| {
        let v = row.get::<JsValue, _, _>(cx, key)?;
        Ok(match kind {
            Kind::Text => v.is_a::<JsString, _>(cx),
            Kind::Time => v.is_a::<JsNumber, _>(cx),
            _ => false,
        })
    })
}

fn truthy<'a>(cx: &mut FunctionContext<'a>, v: Handle<'a, JsValue>) -> NeonResult<bool> {
    let this = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [v])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn invitation_record<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let read = cx.argument::<JsFunction>(0)?;
    let millis = cx.argument::<JsObject>(1)?;
    let this = cx.undefined();
    let mut fields = Vec::new();
    for (name, kind) in invitations::FIELDS {
        let key = cx.string(name);
        let value = if kind == Kind::Time {
            this.upcast()
        } else {
            read.call(cx, this, [key.upcast()])?
        };
        let present = matches!(kind, Kind::OptionalText | Kind::OptionalTime) && truthy(cx, value)?;
        let field =
            match invitations::record_field(kind, present) {
                invitations::RecordField::Keep => value,
                invitations::RecordField::ReadAgain => read.call(cx, this, [key.upcast()])?,
                invitations::RecordField::Millis => millis
                    .get::<JsFunction, _, _>(cx, name)?
                    .call(cx, this, [])?,
                invitations::RecordField::Omit => continue,
            };
        fields.push((name, field));
    }
    export_row(cx, fields)
}

#[neon::export]
fn invitation_legacy_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let row = cx.argument::<JsObject>(0)?;
    let date = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    let mut fields = Vec::new();
    for (name, kind) in invitations::FIELDS {
        let value = row.get::<JsValue, _, _>(cx, name)?;
        let nullish = value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx);
        let present = kind == Kind::OptionalTime && truthy(cx, value)?;
        let field = match invitations::legacy_field(kind, present, nullish) {
            Conversion::Keep => value,
            Conversion::Null => cx.null().upcast(),
            Conversion::ToDate => date.call(cx, this, [value])?,
            Conversion::ReadDate => {
                let v = row.get::<JsValue, _, _>(cx, name)?;
                date.call(cx, this, [v])?
            }
        };
        fields.push((name, field));
    }
    export_row(cx, fields)
}

#[neon::export]
fn invitation_match<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let rows = cx.argument::<JsArray>(0)?;
    let matches = cx.argument::<JsFunction>(1)?;
    let this = cx.undefined();
    let found = invitations::find_match(rows.len(cx), |i| -> NeonResult<_> {
        let row = rows.get::<JsValue, _, _>(cx, i)?;
        let matched = matches
            .call(cx, this, [row])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx);
        Ok(matched.then_some(row))
    })?;
    Ok(found.unwrap_or_else(|| cx.null().upcast()))
}

#[neon::export]
fn invitation_create<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let now = cx.argument::<JsNumber>(0)?.value(cx);
    let generate = cx.argument::<JsFunction>(1)?;
    let read = cx.argument::<JsFunction>(2)?;
    let date = cx.argument::<JsFunction>(3)?;
    let this = cx.undefined();
    let fields = invitations::create(now, |input| match input {
        Input::Id => generate.call(cx, this, []),
        Input::Param(key) => {
            let key = cx.string(key);
            read.call(cx, this, [key.upcast()])
        }
        Input::Date(ms) => {
            let ms = cx.number(ms);
            date.call(cx, this, [ms.upcast()])
        }
    })?;
    export_row(cx, fields)
}

fn terms<'a>(
    cx: &mut FunctionContext<'a>,
    fields: Fields<Term<Handle<'a, JsValue>>>,
) -> JsResult<'a, JsObject> {
    let mut out = Vec::new();
    for (key, term) in fields {
        let null = cx.null().upcast();
        let value = match term {
            Term::Value(v) => v,
            Term::Null => null,
            Term::Equals(v) => export_row(cx, vec![("equals", v)])?.upcast(),
            Term::Greater(v) => export_row(cx, vec![("gt", v)])?.upcast(),
            Term::NotNull => export_row(cx, vec![("not", null)])?.upcast(),
        };
        out.push((key, value));
    }
    export_row(cx, out)
}

fn update<'a>(cx: &mut FunctionContext<'a>, change: Change) -> JsResult<'a, JsObject> {
    let read = cx.argument::<JsFunction>(0)?;
    let this = cx.undefined();
    let plan = invitations::update(change, |input| match input {
        UpdateInput::Param(key) => {
            let key = cx.string(key);
            read.call(cx, this, [key.upcast()])
        }
        UpdateInput::Now => cx.argument::<JsFunction>(1)?.call(cx, this, []),
    })?;
    let filter = terms(cx, plan.filter)?;
    let data = terms(cx, plan.data)?;
    export_row(
        cx,
        vec![("where", filter.upcast()), ("data", data.upcast())],
    )
}

#[neon::export]
fn invitation_claim<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    update(cx, Change::Claim)
}

#[neon::export]
fn invitation_release<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    update(cx, Change::Release)
}

#[neon::export]
fn invitation_revoke<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    update(cx, Change::Revoke)
}
