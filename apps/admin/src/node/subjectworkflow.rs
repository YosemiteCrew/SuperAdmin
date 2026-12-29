use crate::subjectworkflow::{self, Event, SECTION_LIMIT, Section};
use neon::prelude::*;

macro_rules! row {
    ($cx:expr, $($key:expr => $value:expr),+ $(,)?) => {{
        let fields = vec![$(($key, $value.upcast::<JsValue>())),+];
        super::export_row($cx, fields)?
    }};
}

#[neon::export]
fn subject_request_id<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let id = cx.argument::<JsValue>(0)?;
    let length = id
        .downcast::<JsString, _>(cx)
        .ok()
        .map(|s| s.size_utf16(cx));
    Ok(if subjectworkflow::valid_request_id(length) {
        id
    } else {
        cx.null().upcast()
    })
}

#[neon::export]
fn subject_email_input<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let value = cx.argument::<JsValue>(0)?;
    match value.downcast::<JsString, _>(cx) {
        Ok(key) => Ok(key),
        Err(_) => {
            let error = cx.argument::<JsFunction>(1)?;
            let message = cx.string("Subject email must be a string.");
            let invalid = error.construct(cx, [message.upcast()])?;
            cx.throw(invalid)
        }
    }
}

fn audit<'a>(cx: &mut FunctionContext<'a>, event: Event) -> JsResult<'a, JsObject> {
    let request = cx.argument::<JsObject>(1)?;
    Ok(row!(cx,
        "action" => cx.string(event.action()),
        "actorId" => cx.argument::<JsValue>(0)?,
        "targetType" => cx.string("data_request"),
        "targetId" => request.get_value(cx, "id")?,
        "targetLabel" => request.get_value(cx, "type")?
    ))
}

#[neon::export]
fn subject_export_event<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    audit(cx, Event::Export)
}

#[neon::export]
fn subject_erasure_event<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    audit(cx, Event::Erased)
}

#[neon::export]
fn subject_authorization<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(1)?;
    let Ok(request) = value.downcast::<JsObject, _>(cx) else {
        return Ok(cx.null().upcast());
    };
    let kind = request.get_value(cx, "type")?;
    match Event::authorization(super::string(cx, kind).as_deref()) {
        Some(event) => Ok(audit(cx, event)?.upcast()),
        None => Ok(cx.null().upcast()),
    }
}

#[neon::export]
fn authorized_subject<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let approved = cx.argument::<JsBoolean>(0)?;
    if !approved.value(cx) {
        return Ok(cx.null().upcast());
    }
    let request = cx.argument::<JsObject>(1)?;
    Ok(row!(cx, "email" => request.get_value(cx, "subjectEmail")?).upcast())
}

#[neon::export]
fn subject_download<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    Ok(row!(cx,
        "json" => cx.argument::<JsValue>(0)?,
        "auditRecorded" => cx.argument::<JsValue>(1)?
    ))
}

fn page<'a>(cx: &mut FunctionContext<'a>, section: Section) -> JsResult<'a, JsObject> {
    let order = order(cx, section)?;
    Ok(row!(cx, "orderBy" => order, "take" => cx.number(SECTION_LIMIT)))
}

fn order<'a>(cx: &mut FunctionContext<'a>, section: Section) -> JsResult<'a, JsObject> {
    Ok(row!(cx, section.order_key() => cx.string("desc")))
}

fn request_order<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let order_by = JsArray::new(cx, 2);
    let received = order(cx, Section::Requests)?;
    let id = row!(cx, "id" => cx.string("desc"));
    order_by.set(cx, 0, received)?;
    order_by.set(cx, 1, id)?;
    Ok(order_by)
}

#[neon::export]
fn subject_export_queries<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    if cx.argument::<JsBoolean>(1)?.value(cx) {
        return Ok(cx.null().upcast());
    }
    let email = subject_email_input(cx)?;
    let lead = row!(cx,
        "where" => row!(cx, "email" => email),
        "include" => row!(cx, "requests" => page(cx, Section::Submissions)?)
    );
    let consent = row!(cx,
        "where" => row!(cx, "email" => email),
        "orderBy" => order(cx, Section::Subjects)?,
        "take" => cx.number(SECTION_LIMIT),
        "include" => row!(cx, "events" => page(cx, Section::Events)?)
    );
    let requests = row!(cx,
        "where" => row!(cx, "subjectEmail" => email),
        "orderBy" => request_order(cx)?,
        "take" => cx.number(SECTION_LIMIT)
    );
    Ok(row!(cx, "lead" => lead, "consent" => consent, "requests" => requests).upcast())
}

#[neon::export]
fn subject_export_report<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let (lead, consent, requests) = if cx.len() == 2 {
        (
            cx.null().upcast(),
            cx.empty_array().upcast(),
            cx.empty_array().upcast(),
        )
    } else {
        (
            cx.argument::<JsValue>(2)?,
            cx.argument::<JsValue>(3)?,
            cx.argument::<JsValue>(4)?,
        )
    };
    Ok(row!(cx,
        "exportedAt" => cx.argument::<JsValue>(0)?,
        "subjectEmail" => cx.argument::<JsValue>(1)?,
        "lead" => lead,
        "consent" => consent,
        "dataRequests" => requests
    ))
}

#[neon::export]
fn subject_erasure_queries<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    if cx.argument::<JsBoolean>(1)?.value(cx) {
        return Ok(cx.null().upcast());
    }
    let email = subject_email_input(cx)?;
    let erased = cx.argument::<JsString>(2)?;
    let filter = |cx: &mut FunctionContext<'a>, field| -> JsResult<'a, JsObject> {
        Ok(row!(cx, field => row!(cx, "equals" => email)))
    };
    let contacts = row!(cx, "where" => row!(cx, "lead" => filter(cx, "email")?));
    let subjects =
        row!(cx, "where" => filter(cx, "email")?, "select" => row!(cx, "id" => cx.boolean(true)));
    let events = row!(cx, "where" => row!(cx, "subject" => filter(cx, "email")?));
    let requests = row!(cx, "where" => filter(cx, "subjectEmail")?);
    let leads = row!(cx, "where" => filter(cx, "email")?);
    let redact = row!(cx,
        "where" => filter(cx, "subjectEmail")?,
        "data" => row!(cx, "subjectEmail" => erased, "notes" => cx.null())
    );
    Ok(row!(cx,
        "contacts" => contacts,
        "subjects" => subjects,
        "events" => events,
        "requests" => requests,
        "leads" => leads,
        "redact" => redact
    )
    .upcast())
}

#[neon::export]
fn subject_event_update<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let ids = cx.argument::<JsValue>(0)?;
    Ok(row!(cx,
        "where" => row!(cx, "subjectId" => row!(cx, "in" => ids)),
        "data" => row!(cx, "userAgent" => cx.null())
    ))
}

#[neon::export]
fn subject_consent_update<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let id = cx.argument::<JsValue>(0)?;
    let replacement = cx.argument::<JsString>(1)?;
    Ok(row!(cx,
        "where" => row!(cx, "id" => id),
        "data" => row!(cx,
            "email" => cx.null(),
            "userId" => cx.null(),
            "consentId" => replacement
        )
    ))
}

#[neon::export]
fn subject_erasure_counts<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let values = if cx.is_empty() {
        [cx.number(0).upcast(); 5]
    } else {
        [
            cx.argument::<JsValue>(0)?,
            cx.argument::<JsValue>(1)?,
            cx.argument::<JsValue>(2)?,
            cx.argument::<JsValue>(3)?,
            cx.argument::<JsValue>(4)?,
        ]
    };
    let (deleted, retained) = subjectworkflow::counts(values);
    Ok(row!(cx,
        "deleted" => super::export_row(cx, deleted.into())?,
        "retained" => super::export_row(cx, retained.into())?
    ))
}

#[neon::export]
fn subject_erasure_report<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    Ok(row!(cx,
        "erasedAt" => cx.argument::<JsValue>(0)?,
        "subjectEmail" => cx.argument::<JsValue>(1)?,
        "deleted" => cx.argument::<JsValue>(2)?,
        "retained" => cx.argument::<JsValue>(3)?
    ))
}
