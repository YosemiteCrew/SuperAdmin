use crate::analyticspage as page;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn analytics_query<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let tenant = cx.string("public");
    let limit = cx.number(page::LIMIT as f64);
    super::export_row(
        cx,
        vec![("tenantId", tenant.upcast()), ("limit", limit.upcast())],
    )
}

fn times(cx: &mut FunctionContext) -> NeonResult<Vec<f64>> {
    let array = cx.argument::<JsArray>(0)?;
    (0..array.len(cx))
        .map(|i| Ok(array.get::<JsNumber, _, _>(cx, i)?.value(cx)))
        .collect()
}

fn optional<'a>(cx: &mut FunctionContext<'a>, text: Option<String>) -> Handle<'a, JsValue> {
    match text {
        Some(text) => cx.string(text).upcast(),
        None => cx.undefined().upcast(),
    }
}

#[neon::export]
fn analytics_activity<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let times = times(cx)?;
    let now = cx.argument::<JsNumber>(1)?.value(cx);
    let size = cx.argument::<JsNumber>(2)?.value(cx) as usize;
    let hint = optional(cx, page::sample_hint(size));
    let week = cx.string(page::recent(&times, now, 7).to_string());
    let month = cx.string(page::recent(&times, now, 30).to_string());
    super::export_row(
        cx,
        vec![
            ("sampleHint", hint),
            ("last7", week.upcast()),
            ("last30", month.upcast()),
        ],
    )
}

fn password(mut cx: FunctionContext) -> JsResult<JsBoolean> {
    let recipe = cx.argument::<JsValue>(0)?;
    let email = cx.string("emailpassword");
    let matches = recipe.strict_equals(&mut cx, email);
    Ok(cx.boolean(matches))
}

fn verified_password(mut cx: FunctionContext) -> JsResult<JsValue> {
    let recipe = cx.argument::<JsValue>(0)?;
    let email = cx.string("emailpassword");
    if !recipe.strict_equals(&mut cx, email) {
        return Ok(cx.boolean(false).upcast());
    }
    let verified = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    verified.call(&mut cx, receiver, [])
}

#[neon::export]
fn analytics_verification<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let size = cx.argument::<JsNumber>(0)?.value(cx) as u32;
    let some = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    let password = JsFunction::new(cx, password)?;
    let verified = JsFunction::new(cx, verified_password)?;
    let mut matches = |index, predicate: Handle<'a, JsFunction>| -> NeonResult<bool> {
        let i = cx.number(index);
        Ok(some
            .call(cx, receiver, [i.upcast::<JsValue>(), predicate.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    };
    let mut accounts = Vec::new();
    for index in 0..size {
        if matches(index, password)? {
            accounts.push(index);
        }
    }
    let mut count = 0;
    for &index in &accounts {
        if matches(index, verified)? {
            count += 1;
        }
    }
    let (value, sub) = page::verification(count, accounts.len());
    let value = cx.string(value);
    let sub = optional(cx, sub);
    super::export_row(cx, vec![("value", value.upcast()), ("sub", sub)])
}

#[neon::export]
fn analytics_methods<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let groups = cx.argument::<JsArray>(0)?;
    let mut methods = page::Methods::default();
    let mut labels = Vec::new();
    for i in 0..groups.len(cx) {
        let recipes = groups.get::<JsArray, _, _>(cx, i)?;
        let mut keys = Vec::new();
        for j in 0..recipes.len(cx) {
            let label = recipes.get::<JsString, _, _>(cx, j)?;
            keys.push((labels.len(), label.to_utf16(cx)));
            labels.push(label);
        }
        methods.add(keys);
    }
    let rows = methods.ranked();
    if rows.is_empty() {
        return Ok(cx.null().upcast());
    }
    let result = JsArray::new(cx, rows.len());
    for (i, (index, count)) in rows.into_iter().enumerate() {
        let size = groups.len(cx) as usize;
        let share = optional(cx, page::percentage(count, size));
        let count = cx.number(count as f64);
        let row = super::export_row(
            cx,
            vec![
                ("method", labels[index].upcast()),
                ("count", count.upcast()),
                ("share", share),
            ],
        )?;
        result.set(cx, i as u32, row)?;
    }
    Ok(result.upcast())
}

#[neon::export]
fn analytics_trend<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let times = times(cx)?;
    let today = cx.argument::<JsNumber>(1)?.value(cx);
    let format = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let days = page::trend(&times, today);
    let peak = page::peak(&days);
    let max = peak.map_or(1, |i| days[i].1);
    let trend = JsArray::new(cx, days.len());
    let mut peak_day = cx.undefined().upcast::<JsValue>();
    for (i, (start, count)) in days.into_iter().enumerate() {
        let date = cx.number(start);
        let label = format.call(cx, receiver, [date.upcast::<JsValue>()])?;
        let width = cx.number(page::width(count, max)).to_string(cx)?.value(cx);
        let width = cx.string(format!("{width}%"));
        let amount = cx.number(count as f64);
        let day = super::export_row(
            cx,
            vec![
                ("label", label),
                ("count", amount.upcast()),
                ("width", width.upcast()),
            ],
        )?;
        trend.set(cx, i as u32, day)?;
        if peak == Some(i) {
            let suffix = cx.string(if count == 1 { "" } else { "s" });
            day.set(cx, "suffix", suffix)?;
            peak_day = day.upcast();
        }
    }
    super::export_row(cx, vec![("trend", trend.upcast()), ("peakDay", peak_day)])
}

#[neon::export]
fn analytics_mfa<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let stats = cx.argument::<JsObject>(0)?;
    let total = |cx: &mut FunctionContext<'a>| -> NeonResult<f64> {
        Ok(stats.get::<JsNumber, _, _>(cx, "total")?.value(cx))
    };
    let text = |cx: &mut FunctionContext<'a>, field: &'static str| -> NeonResult<String> {
        Ok(stats.get_value(cx, field)?.to_string(cx)?.value(cx))
    };
    let value = if total(cx)? > 0.0 {
        format!("{}%", text(cx, "adoptionPct")?)
    } else {
        "N/A".into()
    };
    let sub = if total(cx)? > 0.0 {
        Some(format!(
            "{} of {} sampled users",
            text(cx, "mfaEnabled")?,
            text(cx, "total")?
        ))
    } else {
        None
    };
    let hint = if total(cx)? > 0.0 {
        Some(format!(
            "Sample of {} users, refreshed every 5 min",
            text(cx, "total")?
        ))
    } else {
        None
    };
    let value = cx.string(value);
    let sub = optional(cx, sub);
    let hint = optional(cx, hint);
    super::export_row(
        cx,
        vec![("value", value.upcast()), ("sub", sub), ("hint", hint)],
    )
}

#[neon::export]
fn analytics_method_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let row = cx.argument::<JsObject>(0)?;
    let method = row.get::<JsString, _, _>(cx, "method")?;
    let count = row.get::<JsNumber, _, _>(cx, "count")?.value(cx) as usize;
    let share = row.get::<JsString, _, _>(cx, "share")?.value(cx);
    let create = cx.argument::<JsFunction>(1)?;
    let icons = cx.argument::<JsObject>(2)?;
    let describe = cx.argument::<JsFunction>(3)?;
    page::method_row(&method.value(cx), count, &share, |tag, props, children| {
        let component = match tag {
            "Method" => {
                let receiver = cx.undefined();
                return describe.call(cx, receiver, [method.upcast::<JsValue>()]);
            }
            "Mail" | "Google" | "Phone" | "Key" => icons.get_value(cx, tag)?,
            _ => cx.string(tag).upcast(),
        };
        let key = (tag == "tr").then(|| method.upcast());
        super::views::render(cx, create, component, props, key, children)
    })
}

#[neon::export]
fn analytics_panels<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(chart), rows, create, star) = cx.args::<(
        Json<page::Chart>,
        Handle<JsValue>,
        Handle<JsFunction>,
        Handle<JsValue>,
    )>()?;
    let rows = if rows.is_a::<JsNull, _>(cx) {
        None
    } else {
        Some(rows.downcast_or_throw::<JsArray, _>(cx)?.upcast())
    };
    page::panels(chart, rows, |tag, props, children| {
        let component = match tag {
            "Text" => return Json(props).try_into_js(cx).map(|v| v.upcast()),
            "Sparkles" => star,
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, component, props, None, children)
    })
}
