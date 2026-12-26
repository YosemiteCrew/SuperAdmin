use super::property;
use crate::adoption::{self, Stats};
use neon::prelude::*;

fn enabled<'a>(cx: &mut FunctionContext<'a>, row: Handle<'a, JsObject>) -> NeonResult<bool> {
    let status = row.get_value(cx, "status")?;
    let settled = super::string(cx, status).unwrap_or_default();
    if !adoption::eligible(&settled, || {
        let value = row.get_value(cx, "value")?;
        let status = property(cx, value, "status")?;
        Ok::<_, neon::result::Throw>(super::string(cx, status).unwrap_or_default())
    })? {
        return Ok(false);
    }
    let value = row.get_value(cx, "value")?;
    let devices = property(cx, value, "devices")?;
    let some = property(cx, devices, "some")?;
    let Ok(some) = some.downcast::<JsFunction, _>(cx) else {
        return cx.throw_type_error("r.value.devices.some is not a function");
    };
    let verified = JsFunction::new(cx, |mut cx| {
        let device = cx
            .argument_opt(0)
            .unwrap_or_else(|| cx.undefined().upcast());
        property(&mut cx, device, "verified")
    })?;
    let present = some.call(cx, devices, [verified.upcast()])?;
    if let Ok(flag) = present.downcast::<JsBoolean, _>(cx) {
        return Ok(flag.value(cx));
    }
    let receiver = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, receiver, [present])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn adoption_stats<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let stats = if cx.is_empty() {
        Stats::default()
    } else {
        let rows = cx.argument::<JsArray>(0)?;
        let length = cx.argument::<JsFunction>(1)?;
        let count = adoption::count(rows.len(cx), |index| {
            let row = rows.get::<JsObject, _, _>(cx, index)?;
            enabled(cx, row)
        })?;
        let mut size = || -> NeonResult<f64> {
            let receiver = cx.undefined();
            Ok(length
                .call(cx, receiver, [])?
                .downcast_or_throw::<JsNumber, _>(cx)?
                .value(cx))
        };
        adoption::stats(count, size()?, size()?)
    };
    let enabled = cx.number(stats.enabled);
    let total = cx.number(stats.total);
    let percentage = cx.number(stats.percentage);
    super::export_row(
        cx,
        vec![
            ("mfaEnabled", enabled.upcast()),
            ("total", total.upcast()),
            ("adoptionPct", percentage.upcast()),
        ],
    )
}
