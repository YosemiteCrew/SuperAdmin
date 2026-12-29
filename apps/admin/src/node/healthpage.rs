use crate::healthpage::{self, Node, Report, Submission};
use neon::prelude::*;

type ValueRef<'a> = Handle<'a, JsValue>;

fn render<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    node: Node<ValueRef<'a>>,
) -> JsResult<'a, JsValue> {
    match node {
        Node::Text(s) => Ok(cx.string(s).upcast()),
        Node::Value(v) => Ok(v),
        Node::Element {
            tag,
            class,
            hidden,
            date_time,
            children,
        } => {
            let mut props = Vec::new();
            if !class.is_empty() {
                props.push(("className", cx.string(class).upcast()));
            }
            if hidden {
                props.push(("aria-hidden", cx.boolean(true).upcast()));
            }
            if let Some(iso) = date_time {
                props.push(("dateTime", iso));
            }
            let mut args = vec![
                cx.string(tag).upcast(),
                super::export_row(cx, props)?.upcast(),
            ];
            for child in children {
                args.push(render(cx, create, child)?);
            }
            let receiver = cx.undefined();
            create.call(cx, receiver, args)
        }
    }
}

fn field<'a>(
    cx: &mut FunctionContext<'a>,
    h: Handle<'a, JsObject>,
    group: &str,
    key: &str,
) -> JsResult<'a, JsValue> {
    h.get::<JsObject, _, _>(cx, group)?.get_value(cx, key)
}

fn equals(cx: &mut FunctionContext, value: ValueRef, expected: &str) -> bool {
    let expected = cx.string(expected);
    value.strict_equals(cx, expected)
}

fn truthy<'a>(cx: &mut FunctionContext<'a>, value: ValueRef<'a>) -> NeonResult<bool> {
    let this = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, this, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

fn configured<'a>(
    cx: &mut FunctionContext<'a>,
    h: Handle<'a, JsObject>,
    group: &str,
) -> NeonResult<bool> {
    let key = field(cx, h, group, "keyConfigured")?;
    truthy(cx, key)
}

fn service_ok<'a>(cx: &mut FunctionContext<'a>, h: Handle<'a, JsObject>) -> NeonResult<bool> {
    let status = field(cx, h, "supertokens", "status")?;
    Ok(equals(cx, status, "ok"))
}

#[neon::export]
fn health_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let h = cx.argument::<JsObject>(0)?;
    let report = cx.argument::<JsValue>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let up = service_ok(cx, h)? && {
        let newest = field(cx, h, "contactIntake", "newestSubmissionAt")?;
        !equals(cx, newest, "unavailable")
    };
    let ready = configured(cx, h, "contactIntake")? && configured(cx, h, "consentIntake")?;
    render(cx, create, healthpage::page(up, ready, report))
}

fn concat<'a>(
    cx: &mut FunctionContext<'a>,
    prefix: &str,
    value: ValueRef<'a>,
    suffix: &str,
) -> JsResult<'a, JsValue> {
    let start = cx.string(prefix);
    let end = cx.string(suffix);
    cx.global::<JsFunction>("String")?
        .get::<JsObject, _, _>(cx, "prototype")?
        .get::<JsFunction, _, _>(cx, "concat")?
        .call(cx, start, [value, end.upcast()])
}

fn submission<'a>(
    cx: &mut FunctionContext<'a>,
    value: ValueRef<'a>,
    now: f64,
) -> NeonResult<Submission<ValueRef<'a>>> {
    if equals(cx, value, "unavailable") {
        return Ok(Submission::Unavailable);
    }
    if !truthy(cx, value)? {
        return Ok(Submission::Empty);
    }
    let date = value.downcast_or_throw::<JsObject, _>(cx)?;
    let iso = date
        .get::<JsFunction, _, _>(cx, "toISOString")?
        .call(cx, date, [])?;
    let locale = cx.string("en-US");
    let options = cx.empty_object();
    options.prop(cx, "dateStyle").set("medium")?;
    options.prop(cx, "timeStyle").set("short")?;
    options.prop(cx, "timeZone").set("UTC")?;
    let formatted = date.get::<JsFunction, _, _>(cx, "toLocaleString")?.call(
        cx,
        date,
        [locale.upcast(), options.upcast()],
    )?;
    let utc = concat(cx, "", formatted, " UTC")?;
    let time = date
        .get::<JsFunction, _, _>(cx, "getTime")?
        .call(cx, date, [])?
        .downcast_or_throw::<JsNumber, _>(cx)?
        .value(cx);
    let age = healthpage::age(now, time, |n| {
        cx.number(n).to_string(cx).map(|s| s.value(cx))
    })?;
    Ok(Submission::Received {
        iso,
        utc,
        age: cx.string(age).upcast(),
    })
}

#[neon::export]
fn health_report<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let h = cx.argument::<JsObject>(0)?;
    let now = cx.argument::<JsNumber>(1)?.value(cx);
    let create = cx.argument::<JsFunction>(2)?;
    let format_uptime = cx.argument::<JsFunction>(3)?;
    let ok = service_ok(cx, h)?;
    let service = if ok {
        let latency = field(cx, h, "supertokens", "latencyMs")?;
        concat(cx, "OK · ", latency, " ms")?
    } else {
        let error = field(cx, h, "supertokens", "error")?;
        concat(cx, "Error · ", error, "")?
    };
    let total = h.get_value(cx, "totalUsers")?;
    let boxed = cx.global::<JsFunction>("Object")?.construct(cx, [total])?;
    let users = boxed
        .get::<JsFunction, _, _>(cx, "toLocaleString")?
        .call(cx, total, [])?;
    let admins = h.get_value(cx, "adminCount")?;
    let env = h.get_value(cx, "env")?;
    let node = h.get_value(cx, "nodeVersion")?;
    let sha = h.get_value(cx, "buildSha")?;
    let build = if equals(cx, sha, "local") {
        cx.string("local dev").upcast()
    } else {
        let sha = h.get_value(cx, "buildSha")?;
        let boxed = cx.global::<JsFunction>("Object")?.construct(cx, [sha])?;
        let start = cx.number(0);
        let end = cx.number(7);
        boxed
            .get::<JsFunction, _, _>(cx, "slice")?
            .call(cx, sha, [start.upcast(), end.upcast()])?
    };
    let seconds = h.get_value(cx, "uptimeSec")?;
    let receiver = cx.undefined();
    let uptime = format_uptime.call(cx, receiver, [seconds])?;
    let rss = field(cx, h, "memory", "rssmb")?;
    let rss = concat(cx, "", rss, " MB")?;
    let used = field(cx, h, "memory", "heapUsedMb")?.to_string(cx)?;
    let total = field(cx, h, "memory", "heapTotalMb")?;
    let heap = concat(cx, " / ", total, " MB")?;
    let heap = cx
        .global::<JsFunction>("String")?
        .get::<JsObject, _, _>(cx, "prototype")?
        .get::<JsFunction, _, _>(cx, "concat")?
        .call(cx, used, [heap])?;
    let contact = configured(cx, h, "contactIntake")?;
    let newest = field(cx, h, "contactIntake", "newestSubmissionAt")?;
    let consent = configured(cx, h, "consentIntake")?;
    let submission = submission(cx, newest, now)?;
    let report = Report {
        ok,
        service,
        users,
        admins,
        env,
        node,
        build,
        uptime,
        rss,
        heap,
        contact,
        submission,
        consent,
    };
    render(cx, create, healthpage::report(report))
}
