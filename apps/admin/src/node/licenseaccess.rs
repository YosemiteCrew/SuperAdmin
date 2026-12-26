use crate::licenseaccess::{self, Check, Decision};
use neon::prelude::*;
use neon::types::extract::Json;

fn evidence(cx: &mut FunctionContext, step: Check) -> NeonResult<bool> {
    let name = match step {
        Check::Bearer => "bearer",
        Check::Verify => "verify",
        Check::Unrevoked => "unrevoked",
        Check::Organization => "organization",
        Check::Domain => "domain",
    };
    let adapter = cx.argument::<JsObject>(1)?;
    let callback = adapter.get::<JsFunction, _, _>(cx, name)?;
    let result = callback.call(cx, adapter, [] as [Handle<JsValue>; 0])?;
    Ok(result.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
}

#[neon::export]
fn license_lookup(cx: &mut FunctionContext) -> NeonResult<Json<Decision>> {
    let configured = cx.argument::<JsBoolean>(0)?.value(cx);
    licenseaccess::lookup(configured, |step| evidence(cx, step)).map(Json)
}

#[neon::export]
fn license_access(cx: &mut FunctionContext) -> NeonResult<Json<Decision>> {
    let found = cx.argument::<JsBoolean>(0)?.value(cx);
    licenseaccess::authorize(found, |step| evidence(cx, step)).map(Json)
}
