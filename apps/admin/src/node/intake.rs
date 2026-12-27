use crate::intake::{FIELDS, Step, Stored, valid_email};
use neon::prelude::*;

type Value<'a> = Handle<'a, JsValue>;
type Row<'a> = Handle<'a, JsObject>;

macro_rules! row {
    ($cx:ident, $(($key:expr, $value:expr)),* $(,)?) => {{
        let fields = vec![$(($key, $value.upcast::<JsValue>())),*];
        super::export_row($cx, fields)?
    }};
}

fn truthy(cx: &mut FunctionContext, value: Value) -> NeonResult<bool> {
    let boolean = cx.global::<JsFunction>("Boolean")?;
    let this = cx.undefined();
    Ok(boolean
        .call(cx, this, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

fn absent(cx: &mut FunctionContext, value: Value) -> bool {
    value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx)
}

fn nullable<'a>(cx: &mut FunctionContext<'a>, input: Row<'a>, key: &str) -> JsResult<'a, JsValue> {
    let value = input.get_value(cx, key)?;
    Ok(if absent(cx, value) {
        cx.null().upcast()
    } else {
        value
    })
}

fn now<'a>(cx: &mut FunctionContext<'a>, date: Handle<'a, JsFunction>) -> JsResult<'a, JsValue> {
    Ok(date.construct(cx, [] as [Value; 0])?.upcast())
}

#[neon::export]
fn intake_sourced(cx: &mut FunctionContext) -> NeonResult<bool> {
    let input = cx.argument::<JsValue>(0)?;
    let email = cx.argument::<JsValue>(1)?;
    let valid = email
        .downcast::<JsString, _>(cx)
        .is_ok_and(|s| valid_email(&s.value(cx)));
    if !valid
        || !(2..=4).all(|i| {
            cx.argument_opt(i)
                .is_some_and(|v| v.is_a::<JsUndefined, _>(cx) || v.is_a::<JsString, _>(cx))
        })
    {
        return cx.throw_type_error("Contact submission contains invalid identity fields.");
    }
    let id = input
        .downcast_or_throw::<JsObject, _>(cx)?
        .get_value(cx, "sourceRequestId")?;
    truthy(cx, id)
}

fn stringify<'a>(cx: &mut FunctionContext<'a>, value: Value<'a>) -> JsResult<'a, JsValue> {
    let string = cx.global::<JsFunction>("String")?;
    let this = cx.undefined();
    string.call(cx, this, [value])
}

#[neon::export]
fn intake_prepare<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let input = cx.argument::<JsObject>(0)?;
    let sourced = cx.argument::<JsBoolean>(1)?;
    let clock = cx.argument::<JsFunction>(2)?;
    let email = input.get_value(cx, "email")?;
    let mut fields = [
        input.get_value(cx, "name")?,
        input.get_value(cx, "company")?,
        input.get_value(cx, "phone")?,
    ];
    let (id, mut date) = if sourced.value(cx) {
        (
            input.get_value(cx, "sourceRequestId")?,
            input.get_value(cx, "submittedAt")?,
        )
    } else {
        (cx.undefined().upcast(), cx.undefined().upcast())
    };
    let email = stringify(cx, email)?;
    for value in &mut fields {
        if !value.is_a::<JsUndefined, _>(cx) {
            *value = stringify(cx, *value)?;
        }
    }
    if sourced.value(cx) && absent(cx, date) {
        date = now(cx, clock)?;
    }
    let mut fills = [false; 3];
    for (flag, value) in fills.iter_mut().zip(fields) {
        *flag = truthy(cx, value)?;
    }
    let include = row!(
        cx,
        (
            "lead",
            row!(cx, ("select", row!(cx, ("email", cx.boolean(true)))))
        )
    );
    Ok(row!(
        cx,
        ("input", input),
        ("fills", cx.boxed(Fills(fills))),
        ("sourced", sourced),
        ("email", email),
        ("name", fields[0]),
        ("company", fields[1]),
        ("phone", fields[2]),
        ("id", id),
        ("date", date),
        ("include", include)
    ))
}

fn source<'a>(cx: &mut FunctionContext<'a>, input: Row<'a>) -> JsResult<'a, JsValue> {
    let url = input.get_value(cx, "sourceUrl")?;
    Ok(if absent(cx, url) {
        cx.string("contact-us").upcast()
    } else {
        url
    })
}

fn opted_in(cx: &mut FunctionContext, input: Row) -> NeonResult<bool> {
    let consent = input.get_value(cx, "newsletterConsent")?;
    truthy(cx, consent)
}

fn requests<'a>(cx: &mut FunctionContext<'a>, input: Row<'a>) -> JsResult<'a, JsObject> {
    Ok(row!(
        cx,
        (
            "create",
            row!(
                cx,
                ("subject", nullable(cx, input, "subject")?),
                ("message", input.get_value(cx, "message")?),
                ("sourceUrl", nullable(cx, input, "sourceUrl")?)
            )
        )
    ))
}

fn call<'a>(
    cx: &mut FunctionContext<'a>,
    db: Row<'a>,
    model: &str,
    method: &str,
    build: impl FnOnce(&mut FunctionContext<'a>) -> JsResult<'a, JsObject>,
) -> JsResult<'a, JsValue> {
    let table = db.get::<JsObject, _, _>(cx, model)?;
    let action = table.get::<JsFunction, _, _>(cx, method)?;
    let query = build(cx)?;
    action.call(cx, table, [query.upcast()])
}

impl Finalize for Step {}

struct Fills([bool; 3]);
impl Finalize for Fills {}

fn work<'a>(
    cx: &mut FunctionContext<'a>,
    step: Step,
    lead: Value<'a>,
    pending: Value<'a>,
) -> JsResult<'a, JsObject> {
    Ok(row!(
        cx,
        ("step", cx.boxed(step)),
        ("lead", lead),
        ("pending", pending)
    ))
}

#[neon::export]
fn intake_start<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let ctx = cx.argument::<JsObject>(0)?;
    let db = cx.argument::<JsObject>(1)?;
    let clock = cx.argument::<JsFunction>(2)?;
    let input = ctx.get::<JsObject, _, _>(cx, "input")?;
    let sourced = ctx.get::<JsBoolean, _, _>(cx, "sourced")?.value(cx);
    let email = ctx.get_value(cx, "email")?;
    let pending = call(cx, db, "contactLead", "upsert", |cx| {
        let mut create = vec![
            ("email", email),
            ("name", nullable(cx, ctx, "name")?),
            ("company", nullable(cx, ctx, "company")?),
            ("phone", nullable(cx, ctx, "phone")?),
            (
                "newsletterConsent",
                input.get_value(cx, "newsletterConsent")?,
            ),
            (
                "consentAt",
                if opted_in(cx, input)? {
                    now(cx, clock)?
                } else {
                    cx.null().upcast()
                },
            ),
            (
                "consentSource",
                if opted_in(cx, input)? {
                    source(cx, input)?
                } else {
                    cx.null().upcast()
                },
            ),
        ];
        if sourced {
            create.push(("createdAt", ctx.get_value(cx, "date")?));
        } else {
            create.push(("requests", requests(cx, input)?.upcast()));
        }
        let mut update = Vec::new();
        if opted_in(cx, input)? {
            update.push(("newsletterConsent", cx.boolean(true).upcast()));
            update.push(("consentAt", now(cx, clock)?));
            update.push(("consentSource", source(cx, input)?));
        }
        if !sourced {
            update.push(("requests", requests(cx, input)?.upcast()));
        }
        Ok(row!(
            cx,
            ("where", row!(cx, ("email", email))),
            ("create", super::export_row(cx, create)?),
            ("update", super::export_row(cx, update)?)
        ))
    })?;
    let lead = cx.undefined().upcast();
    work(cx, Step::Upsert, lead, pending)
}

fn observed<'a>(
    cx: &mut FunctionContext<'a>,
    step: Step,
    result: Value<'a>,
    input: Row<'a>,
    email: Value<'a>,
) -> NeonResult<Stored> {
    if !matches!(step, Step::Lookup | Step::FindOldest | Step::Verify) || !truthy(cx, result)? {
        return Ok(Stored::Missing);
    }
    if step == Step::FindOldest {
        return Ok(Stored::Same);
    }
    let stored = result.downcast_or_throw::<JsObject, _>(cx)?;
    let owner = stored
        .get::<JsObject, _, _>(cx, "lead")?
        .get_value(cx, "email")?;
    if owner.strict_equals(cx, email) {
        let subject = stored.get_value(cx, "subject")?;
        let expected = nullable(cx, input, "subject")?;
        if subject.strict_equals(cx, expected) {
            let message = stored.get_value(cx, "message")?;
            let expected = input.get_value(cx, "message")?;
            if message.strict_equals(cx, expected) {
                return Ok(Stored::Same);
            }
        }
    }
    Ok(Stored::Different)
}

fn array<'a>(cx: &mut FunctionContext<'a>, items: Vec<Value<'a>>) -> JsResult<'a, JsValue> {
    let array = cx.global::<JsFunction>("Array")?;
    array
        .get::<JsFunction, _, _>(cx, "of")?
        .call(cx, array, items)
}

#[neon::export]
fn intake_next<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let ctx = cx.argument::<JsObject>(0)?;
    let db = cx.argument::<JsObject>(1)?;
    let previous = cx.argument::<JsObject>(2)?;
    let result = cx.argument::<JsValue>(3)?;
    let step = **previous.get::<JsBox<Step>, _, _>(cx, "step")?;
    let lead = if step == Step::Upsert {
        result
    } else {
        previous.get_value(cx, "lead")?
    };
    let sourced = ctx.get::<JsBoolean, _, _>(cx, "sourced")?.value(cx);
    let input = ctx.get::<JsObject, _, _>(cx, "input")?;
    let email = ctx.get_value(cx, "email")?;
    let date = ctx.get_value(cx, "date")?;
    let id = ctx.get_value(cx, "id")?;
    let fills = ctx.get::<JsBox<Fills>, _, _>(cx, "fills")?.0;
    let next = step.next(sourced, fills, observed(cx, step, result, input, email)?);
    let lead_id = |cx: &mut FunctionContext<'a>| {
        lead.downcast_or_throw::<JsObject, _>(cx)?
            .get_value(cx, "id")
    };
    let fill = |cx: &mut FunctionContext<'a>, key: &'static str| {
        call(cx, db, "contactLead", "updateMany", |cx| {
            let filter = if sourced {
                row!(cx, ("id", lead_id(cx)?), (key, cx.null()))
            } else {
                row!(cx, ("email", row!(cx, ("equals", email))), (key, cx.null()))
            };
            Ok(row!(
                cx,
                ("where", filter),
                ("data", row!(cx, (key, ctx.get_value(cx, key)?)))
            ))
        })
    };
    use Step::*;
    let pending = match next {
        Backdate => call(cx, db, "contactLead", "updateMany", |cx| {
            Ok(row!(
                cx,
                (
                    "where",
                    row!(
                        cx,
                        ("id", lead_id(cx)?),
                        ("createdAt", row!(cx, ("gt", date)))
                    )
                ),
                ("data", row!(cx, ("createdAt", date)))
            ))
        })?,
        Fill(i) => fill(cx, FIELDS[i])?,
        ParallelFills => {
            let mut updates = Vec::new();
            for (key, present) in FIELDS.into_iter().zip(fills) {
                if present {
                    updates.push(fill(cx, key)?);
                }
            }
            let updates = array(cx, updates)?;
            let promise = cx.global::<JsFunction>("Promise")?;
            promise
                .get::<JsFunction, _, _>(cx, "all")?
                .call(cx, promise, [updates])?
        }
        Lookup | Verify => call(cx, db, "contactRequest", "findUnique", |cx| {
            Ok(row!(
                cx,
                ("where", row!(cx, ("sourceRequestId", id))),
                ("include", ctx.get_value(cx, "include")?)
            ))
        })?,
        FindOldest => call(cx, db, "contactRequest", "findFirst", |cx| {
            Ok(row!(
                cx,
                (
                    "where",
                    row!(
                        cx,
                        ("leadId", lead_id(cx)?),
                        ("sourceRequestId", cx.null()),
                        ("subject", nullable(cx, input, "subject")?),
                        ("message", input.get_value(cx, "message")?)
                    )
                ),
                ("orderBy", row!(cx, ("createdAt", cx.string("asc")))),
                ("select", row!(cx, ("id", cx.boolean(true))))
            ))
        })?,
        Claim => call(cx, db, "contactRequest", "update", |cx| {
            let key = result
                .downcast_or_throw::<JsObject, _>(cx)?
                .get_value(cx, "id")?;
            Ok(row!(
                cx,
                ("where", row!(cx, ("id", key))),
                (
                    "data",
                    row!(cx, ("sourceRequestId", id), ("createdAt", date))
                )
            ))
        })?,
        Insert => call(cx, db, "contactRequest", "createMany", |cx| {
            let item = row!(
                cx,
                ("sourceRequestId", id),
                ("leadId", lead_id(cx)?),
                ("subject", nullable(cx, input, "subject")?),
                ("message", input.get_value(cx, "message")?),
                ("sourceUrl", nullable(cx, input, "sourceUrl")?),
                ("createdAt", date)
            );
            Ok(row!(
                cx,
                ("data", array(cx, vec![item.upcast()])?),
                ("skipDuplicates", cx.boolean(true))
            ))
        })?,
        Conflict => {
            let error = cx.argument::<JsFunction>(4)?.construct(cx, [id])?;
            return cx.throw(error);
        }
        Done => return Ok(cx.null().upcast()),
        Upsert => unreachable!(),
    };
    Ok(work(cx, next, lead, pending)?.upcast())
}
