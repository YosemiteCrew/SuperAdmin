use crate::directory::{self, CONFLICT, Failure};
use neon::prelude::*;

macro_rules! row {
    ($cx:ident, $($key:literal => $value:expr),+ $(,)?) => {{
        let fields = vec![$(($key, $value.upcast::<JsValue>())),+];
        super::export_row($cx, fields)?
    }};
}

#[neon::export]
fn directory_licenses<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let now = cx.argument::<JsValue>(0)?;
    let distinct = cx.empty_array();
    let org = cx.string("orgId");
    distinct.set(cx, 0, org)?;
    Ok(row!(cx,
        "where" => row!(cx, "revokedAt" => cx.null(), "expiresAt" => row!(cx, "gt" => now)),
        "select" => row!(cx, "orgId" => cx.boolean(true)),
        "distinct" => distinct))
}

#[neon::export]
fn directory_listings<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let licenses = cx.argument::<JsObject>(0)?;
    let org = JsFunction::new(cx, |mut cx| {
        let value = cx.argument::<JsValue>(0)?;
        if value.is_a::<JsNull, _>(&mut cx) {
            return cx.throw_type_error(
                "Cannot destructure property 'orgId' of 'object null' as it is null.",
            );
        }
        if value.is_a::<JsUndefined, _>(&mut cx) {
            return cx.throw_type_error(
                "Cannot destructure property 'orgId' of 'undefined' as it is undefined.",
            );
        }
        let license = cx
            .global::<JsFunction>("Object")?
            .construct(&mut cx, [value])?;
        license.get_value(&mut cx, "orgId")
    })?;
    let ids = licenses
        .get::<JsFunction, _, _>(cx, "map")?
        .call(cx, licenses, [org.upcast()])?;
    let yes = cx.boolean(true);
    Ok(row!(cx,
        "where" => row!(cx, "listed" => yes, "orgId" => row!(cx, "in" => ids)),
        "select" => row!(cx, "actorUri" => yes, "orgName" => yes, "instanceHost" => yes, "handle" => yes),
        "orderBy" => row!(cx, "orgName" => cx.string("asc"))))
}

#[neon::export]
fn directory_result<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let rows = cx.argument::<JsValue>(0)?;
    Ok(row!(cx, "body" => row!(cx, "clinics" => rows),
        "init" => row!(cx, "headers" => row!(cx, "Cache-Control" => cx.string("private, max-age=60")))))
}

fn failure<'a>(
    cx: &mut FunctionContext<'a>,
    Failure(status, error): Failure,
) -> JsResult<'a, JsObject> {
    Ok(
        row!(cx, "body" => row!(cx, "error" => cx.string(error)), "init" => row!(cx, "status" => cx.number(status))),
    )
}

#[neon::export]
fn directory_invalid_json<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    failure(cx, directory::INVALID_JSON)
}

fn units<'a>(
    cx: &mut FunctionContext<'a>,
    body: Handle<'a, JsObject>,
    key: &str,
) -> NeonResult<Vec<u16>> {
    Ok(body
        .get_value(cx, key)?
        .downcast::<JsString, _>(cx)
        .map(|s| s.to_utf16(cx))
        .unwrap_or_default())
}

fn text<'a>(cx: &mut FunctionContext<'a>, units: &[u16]) -> JsResult<'a, JsValue> {
    let string = cx.global::<JsFunction>("String")?;
    let args: Vec<_> = units
        .iter()
        .map(|&n| cx.number(n).upcast::<JsValue>())
        .collect();
    string
        .get::<JsFunction, _, _>(cx, "fromCharCode")?
        .call(cx, string, args)
}

fn truthy<'a>(cx: &mut FunctionContext<'a>, value: Handle<'a, JsValue>) -> NeonResult<bool> {
    let this = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn directory_listing<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let value = cx.argument::<JsValue>(0)?;
    let org = cx.argument::<JsString>(1)?;
    let domain = cx.argument::<JsString>(2)?;
    let parse = cx.argument::<JsFunction>(3)?;
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        let kind = value.to_string(cx)?.value(cx);
        return cx.throw_type_error(format!(
            "Cannot read properties of {kind} (reading 'listed')"
        ));
    }
    let body = cx.global::<JsFunction>("Object")?.construct(cx, [value])?;
    if !body.get_value(cx, "listed")?.is_a::<JsBoolean, _>(cx) {
        return failure(cx, directory::INVALID_LISTED);
    }
    let listed = body.get_value(cx, "listed")?;
    let this = cx.undefined();
    if !truthy(cx, listed)? {
        let query = row!(cx, "where" => row!(cx, "orgId" => org), "data" => row!(cx, "listed" => cx.boolean(false)));
        return Ok(row!(cx, "unlist" => query, "body" => row!(cx, "listed" => cx.boolean(false))));
    }
    let name = units(cx, body, "orgName")?;
    let handle = units(cx, body, "handle")?;
    let uri = units(cx, body, "actorUri")?;
    let data = directory::listing(
        cx,
        name,
        handle,
        uri,
        |cx, host| {
            let host = text(cx, host)?;
            let lower = cx
                .global::<JsFunction>("String")?
                .get::<JsObject, _, _>(cx, "prototype")?
                .get::<JsFunction, _, _>(cx, "toLowerCase")?;
            let a = lower.call(cx, host, [])?;
            let b = lower.call(cx, domain, [])?;
            Ok::<_, neon::result::Throw>(a.strict_equals(cx, b))
        },
        |cx, uri| {
            let uri = text(cx, uri)?;
            let Ok(url) = cx.try_catch(|cx| parse.call(cx, this, [uri])) else {
                return Ok(None);
            };
            let url = url.downcast_or_throw::<JsObject, _>(cx)?;
            let protocol = url.get::<JsString, _, _>(cx, "protocol")?.value(cx);
            let host = if protocol == directory::HTTPS {
                url.get::<JsString, _, _>(cx, "hostname")?.to_utf16(cx)
            } else {
                Vec::new()
            };
            Ok(Some((protocol, host)))
        },
    )?;
    let data = match data {
        Ok(data) => data,
        Err(e) => return failure(cx, e),
    };
    let uri = text(cx, &data.uri)?;
    let name = text(cx, &data.name)?;
    let handle = text(cx, &data.handle)?;
    let yes = cx.boolean(true);
    let lookup =
        row!(cx, "where" => row!(cx, "actorUri" => uri), "select" => row!(cx, "orgId" => yes));
    let fields = vec![
        ("instanceHost", domain.upcast()),
        ("actorUri", uri),
        ("orgName", name),
        ("handle", handle),
        ("listed", yes.upcast()),
    ];
    let mut create = vec![("orgId", org.upcast())];
    create.extend_from_slice(&fields);
    let write = row!(cx,
        "where" => row!(cx, "orgId" => org),
        "create" => super::export_row(cx, create)?,
        "update" => super::export_row(cx, fields)?,
    );
    Ok(row!(cx, "lookup" => lookup, "write" => write, "body" => row!(cx, "listed" => yes)))
}

#[neon::export]
fn directory_owner<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let clash = cx.argument::<JsValue>(0)?;
    let org = cx.argument::<JsString>(1)?;
    if truthy(cx, clash)? {
        let row = cx.global::<JsFunction>("Object")?.construct(cx, [clash])?;
        if !row.get_value(cx, "orgId")?.strict_equals(cx, org) {
            return Ok(failure(cx, CONFLICT)?.upcast());
        }
    }
    Ok(cx.null().upcast())
}

fn has<'a>(
    cx: &mut FunctionContext<'a>,
    object: Handle<'a, JsObject>,
    key: &str,
) -> NeonResult<bool> {
    let reflect = cx.global::<JsObject>("Reflect")?;
    let key = cx.string(key);
    Ok(reflect
        .get::<JsFunction, _, _>(cx, "has")?
        .call(cx, reflect, [object.upcast(), key.upcast()])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn directory_conflict<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let error = cx.argument::<JsValue>(0)?;
    let unique = cx.string("P2002");
    if !error.is_a::<JsFunction, _>(cx)
        && let Ok(error) = error.downcast::<JsObject, _>(cx)
        && has(cx, error, "code")?
        && error.get_value(cx, "code")?.strict_equals(cx, unique)
        && has(cx, error, "meta")?
        && {
            let meta = error.get_value(cx, "meta")?;
            meta.is_a::<JsNull, _>(cx) || meta.is_a::<JsObject, _>(cx)
        }
        && !error.get_value(cx, "meta")?.is_a::<JsNull, _>(cx)
        && let Ok(meta) = error.get_value(cx, "meta")?.downcast::<JsObject, _>(cx)
        && has(cx, meta, "target")?
    {
        let target = meta.get_value(cx, "target")?;
        let array = cx.global::<JsFunction>("Array")?;
        let is_array = array
            .get::<JsFunction, _, _>(cx, "isArray")?
            .call(cx, array, [target])?;
        if !truthy(cx, is_array)? {
            return Ok(cx.null().upcast());
        }
        let target = target.downcast_or_throw::<JsObject, _>(cx)?;
        let field = cx.string("actorUri");
        let matches =
            target
                .get::<JsFunction, _, _>(cx, "includes")?
                .call(cx, target, [field.upcast()])?;
        if truthy(cx, matches)? {
            return Ok(failure(cx, CONFLICT)?.upcast());
        }
    }
    Ok(cx.null().upcast())
}
