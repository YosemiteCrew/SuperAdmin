use crate::licenseactions::{self, ActiveToken, Completion};
use neon::prelude::*;
use neon::types::extract::Json;

fn bounded_text(cx: &mut FunctionContext, index: usize, max: usize) -> NeonResult<String> {
    let value = cx.argument::<JsValue>(index)?;
    Ok(value
        .downcast::<JsString, _>(cx)
        .ok()
        .filter(|s| s.size_utf16(cx) <= max)
        .map(|s| s.value(cx))
        .unwrap_or_default())
}

#[neon::export]
fn license_input<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let org = cx.argument::<JsString>(0)?;
    let host = bounded_text(cx, 1, 253)?;
    let tier = bounded_text(cx, 2, 10)?;
    let result = cx.empty_object();
    let validation = licenseactions::validate(org.size_utf16(cx), &host, &tier);
    result.prop(cx, "ok").set(validation.is_ok())?;
    if let Err(error) = validation {
        result.prop(cx, "error").set(error)?;
    } else {
        // Keep the JS handle so unpaired UTF-16 units survive the round trip.
        result.set(cx, "orgId", org)?;
        result.prop(cx, "instanceDomain").set(host)?;
        result.prop(cx, "tier").set(tier)?;
    }
    Ok(result)
}

#[neon::export]
fn license_key_error<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let result = cx.empty_object();
    result.prop(cx, "ok").set(false)?;
    result.prop(cx, "error").set(licenseactions::MISSING_KEY)?;
    Ok(result)
}

#[neon::export]
fn license_issue_plan<'a>(
    cx: &mut FunctionContext<'a>,
    now: f64,
    ttl: f64,
) -> JsResult<'a, JsObject> {
    let time = licenseactions::lifetime(now, ttl);
    let input = cx.argument::<JsObject>(2)?;
    let id = cx.argument::<JsString>(3)?;
    let key_id = cx.argument::<JsValue>(4)?;
    let org = input.get_value(cx, "orgId")?;
    let domain = input.get_value(cx, "instanceDomain")?;
    let tier = input.get_value(cx, "tier")?;
    let claims = cx.empty_object();
    claims.prop(cx, "iss").set("yosemitecrew.com")?;
    claims.set(cx, "sub", org)?;
    claims.prop(cx, "aud").set("activitypub")?;
    claims.set(cx, "jti", id)?;
    claims.prop(cx, "iat").set(time.issued)?;
    claims.prop(cx, "exp").set(time.expires)?;
    claims.set(cx, "orgId", org)?;
    claims.set(cx, "instanceDomain", domain)?;
    claims.set(cx, "tier", tier)?;
    claims.set(cx, "keyId", key_id)?;
    let plan = cx.empty_object();
    plan.set(cx, "claims", claims)?;
    plan.prop(cx, "issuedAt").set(time.issued * 1000.0)?;
    plan.prop(cx, "completion")
        .set(Json(Completion::issued()))?;
    Ok(plan)
}

#[neon::export]
fn license_revocation(cx: &mut FunctionContext) -> NeonResult<Json<Option<ActiveToken>>> {
    Ok(Json(licenseactions::revocation(bounded_text(cx, 0, 64)?)))
}

#[neon::export]
fn license_revoked(won: bool) -> Json<Option<Completion>> {
    Json(Completion::revoked(won))
}
