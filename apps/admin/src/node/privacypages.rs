use crate::privacypages::{
    self, STATS,
    fields::{self, Prop, RequestField},
};
use neon::prelude::*;

type Val<'a> = Handle<'a, JsValue>;

fn truthy<'a>(cx: &mut FunctionContext<'a>, value: Val<'a>) -> NeonResult<bool> {
    let receiver = cx.undefined();
    Ok(cx
        .global::<JsFunction>("Boolean")?
        .call(cx, receiver, [value])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn privacy_contact<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let link = cx.argument::<JsObject>(0)?;
    let id = link.get_value(cx, "fromContact")?;
    if !truthy(cx, id)? {
        return Ok(cx.undefined().upcast());
    }
    let lookup = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    let id = link.get_value(cx, "fromContact")?;
    lookup.call(cx, receiver, [id])
}

#[neon::export]
fn privacy_prefill<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let email = cx.argument::<JsValue>(0)?;
    let kind = cx.argument::<JsValue>(1)?;
    let subject = if email.is_a::<JsNull, _>(cx) {
        cx.undefined().upcast()
    } else {
        email
    };
    super::export_row(cx, vec![("subjectEmail", subject), ("type", kind)])
}

#[neon::export]
fn privacy_register_reads<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let now = cx.argument::<JsValue>(0)?;
    let list = cx.argument::<JsFunction>(1)?;
    let stats = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let rows = list.call(cx, receiver, [])?;
    let counts = stats.call(cx, receiver, [now])?;
    let reads = JsArray::new(cx, 2);
    reads.set(cx, 0, rows)?;
    reads.set(cx, 1, counts)?;
    Ok(reads)
}

#[neon::export]
fn privacy_stat<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let stats = cx.argument::<JsObject>(0)?;
    let index = cx.argument::<JsNumber>(1)?.value(cx) as usize;
    let Some(&(key, label)) = STATS.get(index) else {
        return cx.throw_range_error("Unknown statistic");
    };
    let (value, overdue) = stat_value(cx, stats, key)?;
    let mut fields = vec![("label", cx.string(label).upcast()), ("value", value)];
    if let Some(tone) = privacypages::tone(key, overdue) {
        fields.push(("tone", cx.string(tone).upcast()));
    }
    super::export_row(cx, fields)
}

fn stat_value<'a>(
    cx: &mut FunctionContext<'a>,
    stats: Handle<'a, JsObject>,
    key: &str,
) -> NeonResult<(Val<'a>, f64)> {
    let receiver = cx.undefined();
    let raw = stats.get_value(cx, key)?;
    let value = cx
        .global::<JsFunction>("String")?
        .call(cx, receiver, [raw])?;
    let overdue = if key == "overdue" {
        let count = stats.get_value(cx, key)?;
        cx.global::<JsFunction>("Number")?
            .call(cx, receiver, [count])?
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx)
    } else {
        0.0
    };
    Ok((value, overdue))
}

#[neon::export]
fn privacy_register<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let stats = cx.argument::<JsObject>(0)?;
    let requests = cx.argument::<JsValue>(1)?;
    let now = cx.argument::<JsObject>(2)?;
    let prefill = cx.argument::<JsValue>(3)?;
    let component = cx.argument::<JsValue>(4)?;
    let create = cx.argument::<JsFunction>(5)?;
    let (total, _) = stat_value(cx, stats, STATS[0].0)?;
    let (open, _) = stat_value(cx, stats, STATS[1].0)?;
    let (late, overdue) = stat_value(cx, stats, STATS[2].0)?;
    let millis = now
        .get::<JsFunction, _, _>(cx, "getTime")?
        .call(cx, now, [])?;
    let props = super::export_row(
        cx,
        vec![
            ("requests", requests),
            ("nowMs", millis),
            ("prefill", prefill),
        ],
    )?;
    let receiver = cx.undefined();
    let table = create.call(cx, receiver, [component, props.upcast()])?;
    privacypages::register(
        [total, open, late],
        overdue,
        table,
        |tag, props, children| {
            let element = cx.string(tag).upcast();
            super::views::render(cx, create, element, props, None, children)
        },
    )
}

#[neon::export]
fn privacy_subject<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let request = cx.argument::<JsValue>(0)?;
    if !truthy(cx, request)? {
        let missing = cx.argument::<JsFunction>(1)?;
        let receiver = cx.undefined();
        missing.call(cx, receiver, [])?;
        return cx.throw_error("Missing request");
    }
    let email = request
        .downcast_or_throw::<JsObject, _>(cx)?
        .get_value(cx, "subjectEmail")?;
    super::export_row(cx, vec![("request", request), ("email", email)])
}

#[neon::export]
fn privacy_can_erase(cx: &mut FunctionContext) -> NeonResult<bool> {
    let value = cx.argument::<JsValue>(0)?;
    Ok(privacypages::can_erase(super::string(cx, value).as_deref()))
}

#[neon::export]
fn privacy_current(cx: &mut FunctionContext) -> NeonResult<bool> {
    let id = cx.argument::<JsValue>(0)?;
    let current = cx.argument::<JsValue>(1)?;
    Ok(id.strict_equals(cx, current))
}

fn failed<'a>(cx: &mut FunctionContext<'a>, section: Val<'a>) -> NeonResult<bool> {
    let check = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    Ok(check
        .call(cx, receiver, [section])?
        .downcast_or_throw::<JsBoolean, _>(cx)?
        .value(cx))
}

#[neon::export]
fn privacy_section_count<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let data = cx.argument::<JsObject>(0)?;
    let key = cx.argument::<JsString>(1)?;
    let section = data.get_value(cx, key)?;
    if failed(cx, section)? {
        return Ok(cx.undefined().upcast());
    }
    data.get::<JsObject, _, _>(cx, key)?.get_value(cx, "length")
}

fn read_section<'a>(
    cx: &mut FunctionContext<'a>,
) -> NeonResult<(privacypages::RecordSection, Val<'a>)> {
    let key = cx.argument::<JsString>(0)?.value(cx);
    let value = cx.argument::<JsValue>(1)?;
    let unreadable = failed(cx, value)?;
    let count = if !unreadable && key == "consent" {
        value
            .downcast_or_throw::<JsObject, _>(cx)?
            .get_value(cx, "length")?
            .downcast::<JsNumber, _>(cx)
            .ok()
            .map(|n| n.value(cx))
    } else {
        None
    };
    let section =
        privacypages::record_section(&key, unreadable, value.is_a::<JsNull, _>(cx), count);
    Ok((section, value))
}

#[neon::export]
fn privacy_section<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    use privacypages::RecordSection;
    let (state, value) = read_section(cx)?;
    let fields = match state {
        RecordSection::Unreadable => vec![("kind", cx.string("error").upcast())],
        RecordSection::Empty(what) => vec![
            ("kind", cx.string("empty").upcast()),
            ("what", cx.string(what).upcast()),
        ],
        RecordSection::Content => vec![("kind", cx.string("content").upcast()), ("value", value)],
    };
    super::export_row(cx, fields)
}

#[neon::export]
fn privacy_body<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use privacypages::RecordSection;
    let (state, value) = read_section(cx)?;
    let (class, children) = match state {
        RecordSection::Content => {
            let draw = cx.argument::<JsFunction>(3)?;
            let receiver = cx.undefined();
            return draw.call(cx, receiver, [value]);
        }
        RecordSection::Unreadable => (
            "text-sm text-[color:var(--danger-text)]",
            vec![cx.string(privacypages::UNREADABLE_SECTION).upcast()],
        ),
        RecordSection::Empty(what) => (
            "text-sm text-[color:var(--ink-muted)]",
            vec![
                cx.string("Nothing held: ").upcast(),
                cx.string(what).upcast(),
                cx.string(".").upcast(),
            ],
        ),
    };
    let create = cx.argument::<JsFunction>(4)?;
    let tag = cx.string("p").upcast();
    super::views::render(
        cx,
        create,
        tag,
        serde_json::json!({"className":class}),
        None,
        children,
    )
}

fn lead_fields<'a>(
    cx: &mut FunctionContext<'a>,
    lead: Handle<'a, JsObject>,
    format: Handle<'a, JsFunction>,
) -> NeonResult<[(&'static str, Val<'a>); 7]> {
    let receiver = cx.undefined();
    let name = lead.get_value(cx, "name")?;
    let company = lead.get_value(cx, "company")?;
    let phone = lead.get_value(cx, "phone")?;
    let created = lead.get_value(cx, "createdAt")?;
    let first = format.call(cx, receiver, [created])?;
    let consent = lead.get_value(cx, "newsletterConsent")?;
    let subscribed = truthy(cx, consent)?;
    let mut captured = lead.get_value(cx, "consentAt")?;
    if truthy(cx, captured)? {
        let date = lead.get_value(cx, "consentAt")?;
        captured = format.call(cx, receiver, [date])?;
    }
    let fields = [
        ("Name", name),
        ("Company", company),
        ("Phone", phone),
        ("First seen", first),
        (
            "Newsletter",
            cx.string(privacypages::newsletter(subscribed)).upcast(),
        ),
        ("Consent captured", captured),
        ("Consent source", lead.get_value(cx, "consentSource")?),
    ];
    Ok(fields)
}

#[neon::export]
fn privacy_lead_fields<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let lead = cx.argument::<JsObject>(0)?;
    let format = cx.argument::<JsFunction>(1)?;
    let fields = lead_fields(cx, lead, format)?;
    let rows = JsArray::new(cx, fields.len());
    for (index, (label, value)) in fields.into_iter().enumerate() {
        let label = cx.string(label);
        let row = super::export_row(cx, vec![("label", label.upcast()), ("value", value)])?;
        rows.set(cx, index as u32, row)?;
    }
    Ok(rows)
}

fn consent_decision<'a>(
    cx: &mut FunctionContext<'a>,
    event: Handle<'a, JsObject>,
) -> NeonResult<(&'static str, &'static str)> {
    let flag = event.get_value(cx, "granted")?;
    let (_, class) = privacypages::consent(truthy(cx, flag)?);
    let flag = event.get_value(cx, "granted")?;
    let (label, _) = privacypages::consent(truthy(cx, flag)?);
    Ok((label, class))
}

#[neon::export]
fn privacy_consent<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let event = cx.argument::<JsObject>(0)?;
    let (label, class) = consent_decision(cx, event)?;
    let class = cx.string(class);
    let label = cx.string(label);
    super::export_row(
        cx,
        vec![("className", class.upcast()), ("children", label.upcast())],
    )
}

#[neon::export]
fn privacy_deadline<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let value = cx.argument::<JsValue>(0)?;
    let now = cx.argument::<JsNumber>(1)?.value(cx);
    let due = cx.argument::<JsValue>(2)?;
    deadline_badge(cx, value, now, due)
}

fn deadline_badge<'a>(
    cx: &mut FunctionContext<'a>,
    value: Val<'a>,
    now: f64,
    due: Val<'a>,
) -> JsResult<'a, JsValue> {
    let status = super::string(cx, value);
    let badge = privacypages::deadline(status.as_deref(), now, || {
        let date = due.downcast_or_throw::<JsObject, _>(cx)?;
        let millis = date
            .get::<JsFunction, _, _>(cx, "getTime")?
            .call(cx, date, [])?;
        NeonResult::Ok(millis.downcast_or_throw::<JsNumber, _>(cx)?.value(cx))
    })?;
    let Some(badge) = badge else {
        return Ok(cx.null().upcast());
    };
    let days = cx.number(badge.days);
    let tone = cx.string(badge.tone);
    let row = super::export_row(cx, vec![("days", days.upcast()), ("tone", tone.upcast())])?;
    Ok(row.upcast())
}

#[neon::export]
fn privacy_request_list<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let requests = cx.argument::<JsArray>(0)?;
    let timestamp = cx.argument::<JsNumber>(1)?.value(cx);
    let prefill = cx.argument::<JsValue>(2)?;
    let component = cx.argument::<JsValue>(3)?;
    let create = cx.argument::<JsFunction>(4)?;
    let now = crate::deadlines::time_clip(timestamp).map_or(f64::NAN, |ms| ms as f64);
    let len = requests.len(cx);
    let rows = JsArray::new(cx, len as usize);
    for index in 0..len {
        let value = requests.get_value(cx, index)?;
        if value.is_a::<JsUndefined, _>(cx) && !has_index(cx, requests, index)? {
            continue;
        }
        let request = value.downcast_or_throw::<JsObject, _>(cx)?;
        let row = request_row(cx, request, now)?;
        rows.set(cx, index, row)?;
    }
    let Some(day) = crate::deadlines::latest_received_day(timestamp) else {
        return cx.throw_range_error("Invalid time value");
    };
    let latest = cx.string(day);
    let props = super::export_row(
        cx,
        vec![
            ("requests", rows.upcast()),
            ("maxReceivedOn", latest.upcast()),
            ("prefill", prefill),
        ],
    )?;
    let receiver = cx.undefined();
    create.call(cx, receiver, [component, props.upcast()])
}

fn has_index<'a>(
    cx: &mut FunctionContext<'a>,
    rows: Handle<'a, JsArray>,
    index: u32,
) -> NeonResult<bool> {
    let reflect = cx.global::<JsObject>("Reflect")?;
    let has = reflect.get::<JsFunction, _, _>(cx, "has")?;
    let key = cx.number(index);
    let result = has.call(cx, reflect, [rows.upcast::<JsValue>(), key.upcast()])?;
    Ok(result.downcast_or_throw::<JsBoolean, _>(cx)?.value(cx))
}

fn request_label<'a>(
    cx: &mut FunctionContext<'a>,
    request: Handle<'a, JsObject>,
    field: RequestField,
) -> JsResult<'a, JsValue> {
    let value = request.get_value(cx, field.name())?;
    let label = super::string(cx, value).and_then(|raw| field.label(&raw));
    Ok(match label {
        Some(text) => cx.string(text).upcast(),
        None => value,
    })
}

fn request_row<'a>(
    cx: &mut FunctionContext<'a>,
    request: Handle<'a, JsObject>,
    now: f64,
) -> JsResult<'a, JsObject> {
    let status = request.get_value(cx, "status")?;
    let id = request.get_value(cx, "id")?;
    let email = request.get_value(cx, "subjectEmail")?;
    let label = request_label(cx, request, RequestField::Type)?;
    let date = request.get::<JsObject, _, _>(cx, "receivedAt")?;
    let format = date.get::<JsFunction, _, _>(cx, "toLocaleDateString")?;
    let locale = cx.string("en-US");
    let zone = cx.string("UTC");
    let options = super::export_row(cx, vec![("timeZone", zone.upcast())])?;
    let received = format.call(cx, date, [locale.upcast::<JsValue>(), options.upcast()])?;
    let due = request.get_value(cx, "dueAt")?;
    let deadline = deadline_badge(cx, status, now, due)?;
    super::export_row(
        cx,
        vec![
            ("id", id),
            ("subjectEmail", email),
            ("type", label),
            ("status", status),
            ("received", received),
            ("deadline", deadline),
        ],
    )
}

#[neon::export]
fn privacy_record<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let data = cx.argument::<JsObject>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let count = |cx: &mut FunctionContext<'a>, key: &str| -> NeonResult<Option<Val<'a>>> {
        let value = data.get_value(cx, key)?;
        Ok((!value.is_a::<JsUndefined, _>(cx)).then_some(value))
    };
    let record = privacypages::Record {
        back: data.get_value(cx, "back")?,
        email: data.get_value(cx, "email")?,
        description: vec![
            cx.string("Everything this panel holds about the address, for the ")
                .upcast(),
            data.get_value(cx, "kind")?,
            cx.string(" request received").upcast(),
            cx.string(" ").upcast(),
            data.get_value(cx, "received")?,
            cx.string(". Data held elsewhere in the platform is not covered here.")
                .upcast(),
        ],
        controls: [
            data.get_value(cx, "download")?,
            data.get_value(cx, "erase")?,
        ],
        lead: data.get_value(cx, "lead")?,
        consent: (count(cx, "consentCount")?, data.get_value(cx, "consent")?),
        requests: (count(cx, "requestCount")?, data.get_value(cx, "requests")?),
    };
    privacypages::record(record, |tag, props, children| {
        let element = cx.string(tag).upcast();
        super::views::render(cx, create, element, props, None, children)
    })
}

fn labeled_field<'a>(
    cx: &mut FunctionContext<'a>,
    row: Handle<'a, JsObject>,
    key: &str,
    format: Handle<'a, JsFunction>,
) -> JsResult<'a, JsValue> {
    let value = row.get_value(cx, key)?;
    let receiver = cx.undefined();
    format.call(cx, receiver, [value])
}

#[neon::export]
fn privacy_history<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let selected = cx.argument::<JsValue>(1)?;
    let date = cx.argument::<JsFunction>(2)?;
    let create = cx.argument::<JsFunction>(3)?;
    let mut entries = Vec::new();
    let separator = cx.string(" · ").upcast();
    let dot = cx.string(" ·").upcast();
    let space = cx.string(" ").upcast();
    let due = cx.string(" · due ").upcast();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let summary = [
            labeled_field(cx, row, "receivedAt", date)?,
            separator,
            request_label(cx, row, RequestField::Type)?,
            dot,
            space,
            request_label(cx, row, RequestField::Status)?,
            due,
            labeled_field(cx, row, "dueAt", date)?,
        ];
        let current = row.get_value(cx, "id")?.strict_equals(cx, selected);
        let notes = row.get_value(cx, "notes")?;
        let notes = if truthy(cx, notes)? {
            Some(row.get_value(cx, "notes")?)
        } else {
            None
        };
        entries.push(privacypages::RightsRequest {
            id: row.get_value(cx, "id")?,
            summary,
            current,
            notes,
        });
    }
    privacypages::rights_history(entries, |tag, props, key, children| {
        draw_history(cx, create, tag, props, key, children)
    })
}

fn draw_history<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    tag: &str,
    props: serde_json::Value,
    key: Option<Val<'a>>,
    mut children: Vec<Val<'a>>,
) -> JsResult<'a, JsValue> {
    if matches!(tag, "ul" | "tbody") {
        let items = JsArray::new(cx, children.len());
        for (index, child) in children.drain(..).enumerate() {
            items.set(cx, index as u32, child)?;
        }
        children.push(items.upcast());
    }
    let element = cx.string(tag).upcast();
    super::views::render(cx, create, element, props, key, children)
}

fn string_concat<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsFunction> {
    cx.global::<JsFunction>("String")?
        .get::<JsObject, _, _>(cx, "prototype")?
        .get::<JsFunction, _, _>(cx, "concat")
}

fn detail_suffix<'a>(
    cx: &mut FunctionContext<'a>,
    concat: Handle<'a, JsFunction>,
    data: Handle<'a, JsObject>,
    field: &str,
    prefix: &str,
) -> JsResult<'a, JsValue> {
    let value = data.get_value(cx, field)?;
    if !truthy(cx, value)? {
        return Ok(cx.string("").upcast());
    }
    let text = cx.string(prefix);
    let value = data.get_value(cx, field)?;
    concat.call(cx, text, [value])
}

fn consent_events<'a>(
    cx: &mut FunctionContext<'a>,
    receipt: Handle<'a, JsObject>,
    date: Handle<'a, JsFunction>,
    concat: Handle<'a, JsFunction>,
) -> NeonResult<Vec<privacypages::ConsentEvent<Val<'a>>>> {
    let source = receipt.get::<JsArray, _, _>(cx, "events")?;
    let mut events = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let when = labeled_field(cx, row, "at", date)?;
        let category = row.get_value(cx, "category")?;
        let decision = consent_decision(cx, row)?;
        let source = row.get_value(cx, "source")?;
        let policy = detail_suffix(cx, concat, row, "policyVersion", " · policy ")?;
        let id = receipt.get_value(cx, "id")?;
        let suffix = cx.string(format!("-{index}"));
        let key = concat.call(cx, id, [suffix.upcast::<JsValue>()])?;
        events.push(privacypages::ConsentEvent {
            key,
            when,
            category,
            decision,
            source,
            policy,
        });
    }
    Ok(events)
}

#[neon::export]
fn privacy_ledger<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let date = cx.argument::<JsFunction>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let concat = string_concat(cx)?;
    let mut receipts = Vec::new();
    let prefix = cx.string("Consent id ").upcast();
    let seen = cx.string(" · first seen ").upcast();
    for index in 0..source.len(cx) {
        let receipt = source.get::<JsObject, _, _>(cx, index)?;
        let heading = [
            prefix,
            receipt.get_value(cx, "consentId")?,
            seen,
            labeled_field(cx, receipt, "createdAt", date)?,
            detail_suffix(cx, concat, receipt, "userId", " · linked account ")?,
        ];
        let events = consent_events(cx, receipt, date, concat)?;
        let id = receipt.get_value(cx, "id")?;
        receipts.push(privacypages::ConsentReceipt {
            id,
            heading,
            events,
        });
    }
    let separator = cx.string(" · ").upcast();
    privacypages::consent_ledger(receipts, separator, |tag, props, key, children| {
        draw_history(cx, create, tag, props, key, children)
    })
}

fn contact_submissions<'a>(
    cx: &mut FunctionContext<'a>,
    lead: Handle<'a, JsObject>,
    date: Handle<'a, JsFunction>,
    status: Handle<'a, JsFunction>,
) -> NeonResult<privacypages::Submissions<Val<'a>>> {
    if lead.get::<JsArray, _, _>(cx, "requests")?.len(cx) == 0 {
        return Ok(privacypages::Submissions::Empty([
            cx.string("Nothing held: ").upcast(),
            cx.string("no contact-form submissions from this address")
                .upcast(),
            cx.string(".").upcast(),
        ]));
    }
    let source = lead.get::<JsArray, _, _>(cx, "requests")?;
    let concat = string_concat(cx)?;
    let mut entries = Vec::new();
    let separator = cx.string(" · ").upcast();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let summary = [
            labeled_field(cx, row, "createdAt", date)?,
            separator,
            labeled_field(cx, row, "status", status)?,
            detail_suffix(cx, concat, row, "sourceUrl", " · ")?,
        ];
        let subject = row.get_value(cx, "subject")?;
        let subject = if truthy(cx, subject)? {
            Some(row.get_value(cx, "subject")?)
        } else {
            None
        };
        let message = row.get_value(cx, "message")?;
        let id = row.get_value(cx, "id")?;
        entries.push(privacypages::Submission {
            id,
            summary,
            subject,
            message,
        });
    }
    Ok(privacypages::Submissions::Entries(entries))
}

#[neon::export]
fn privacy_lead<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let lead = cx.argument::<JsObject>(0)?;
    let date = cx.argument::<JsFunction>(1)?;
    let status = cx.argument::<JsFunction>(2)?;
    let create = cx.argument::<JsFunction>(3)?;
    let mut fields = lead_fields(cx, lead, date)?;
    let placeholder = cx.string("—").upcast();
    for (_, value) in &mut fields {
        if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
            *value = placeholder;
        }
    }
    let count = lead.get::<JsArray, _, _>(cx, "requests")?.len(cx);
    let heading = [
        cx.string("Contact submissions (").upcast(),
        cx.number(count).upcast(),
        cx.string(")").upcast(),
    ];
    let submissions = contact_submissions(cx, lead, date, status)?;
    privacypages::contact_record(fields, heading, submissions, |tag, props, key, children| {
        draw_history(cx, create, tag, props, key, children)
    })
}

fn row_deadline<'a>(
    cx: &mut FunctionContext<'a>,
    value: Val<'a>,
) -> NeonResult<Option<privacypages::Deadline>> {
    if value.is_a::<JsNull, _>(cx) {
        return Ok(None);
    }
    let deadline = value.downcast_or_throw::<JsObject, _>(cx)?;
    let days = deadline.get::<JsNumber, _, _>(cx, "days")?.value(cx);
    let tone = deadline.get::<JsString, _, _>(cx, "tone")?.value(cx);
    Ok(Some(privacypages::Deadline {
        days,
        tone: match tone.as_str() {
            "overdue" => "overdue",
            "soon" => "soon",
            _ => "later",
        },
    }))
}

struct RequestList<'a> {
    create: Handle<'a, JsFunction>,
    concat: Handle<'a, JsFunction>,
    link: Val<'a>,
    log: Val<'a>,
    status: Val<'a>,
}

impl<'a> RequestList<'a> {
    fn element(
        &self,
        cx: &mut FunctionContext<'a>,
        component: Val<'a>,
        props: &[Prop<Val<'a>>],
        children: Vec<Val<'a>>,
    ) -> JsResult<'a, JsValue> {
        let attributes = cx.empty_object();
        for &prop in props {
            let (key, value) = match prop {
                Prop::Bound(key, value) => (key, value),
                Prop::Text(key, value) => (key, cx.string(value).upcast()),
                Prop::Required => ("required", cx.boolean(true).upcast()),
            };
            attributes.set(cx, key, value)?;
        }
        let receiver = cx.undefined();
        let mut args = vec![component, attributes.upcast()];
        args.extend(children);
        self.create.call(cx, receiver, args)
    }

    fn key(
        &self,
        cx: &mut FunctionContext<'a>,
        id: Val<'a>,
        kind: Val<'a>,
    ) -> JsResult<'a, JsValue> {
        let start = cx.string("");
        let colon = cx.string(":").upcast();
        self.concat.call(cx, start, [id, colon, kind])
    }

    fn log_form(
        &self,
        cx: &mut FunctionContext<'a>,
        prefill: Val<'a>,
        latest: Val<'a>,
    ) -> JsResult<'a, JsValue> {
        let read = |cx: &mut FunctionContext<'a>, name: &str| -> JsResult<'a, JsValue> {
            if prefill.is_a::<JsNull, _>(cx) || prefill.is_a::<JsUndefined, _>(cx) {
                return Ok(cx.undefined().upcast());
            }
            prefill
                .downcast_or_throw::<JsObject, _>(cx)?
                .get_value(cx, name)
        };
        let email = read(cx, "subjectEmail")?;
        let kind = read(cx, "type")?;
        let children = fields::intake(email, kind, latest, &mut |tag, props, children| {
            let target = cx.string(tag).upcast();
            self.element(cx, target, props, children)
        })?;
        let part = |cx: &mut FunctionContext<'a>, name| {
            let value = read(cx, name)?;
            NeonResult::Ok(
                if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
                    cx.string("").upcast()
                } else {
                    value
                },
            )
        };
        let filled = read(cx, "subjectEmail")?;
        let filled = truthy(cx, filled)?;
        let subject = part(cx, "subjectEmail")?;
        let kind = part(cx, "type")?;
        let key = self.key(cx, subject, kind)?;
        let props = [
            Prop::Bound("key", key),
            Prop::Bound("prefilled", cx.boolean(filled).upcast()),
        ];
        self.element(cx, self.log, &props, children.into())
    }

    fn update(
        &self,
        cx: &mut FunctionContext<'a>,
        row: Handle<'a, JsObject>,
    ) -> JsResult<'a, JsValue> {
        let id = row.get_value(cx, "id")?;
        let status = row.get_value(cx, "status")?;
        let prefix = cx.string("status-");
        let select_id = self.concat.call(cx, prefix, [id])?;
        let label = [
            cx.string("Status for ").upcast(),
            row.get_value(cx, "subjectEmail")?,
        ];
        let children =
            fields::update(id, status, select_id, label, &mut |tag, props, children| {
                let target = cx.string(tag).upcast();
                self.element(cx, target, props, children)
            })?;
        let id = row.get_value(cx, "id")?;
        let status = row.get_value(cx, "status")?;
        let key = self.key(cx, id, status)?;
        self.element(cx, self.status, &[Prop::Bound("key", key)], children.into())
    }

    fn row(
        &self,
        cx: &mut FunctionContext<'a>,
        row: Handle<'a, JsObject>,
    ) -> NeonResult<(privacypages::RequestRow<Val<'a>>, Val<'a>)> {
        let id = row.get_value(cx, "id")?;
        let route = cx.string("/privacy/requests/");
        let target = row.get_value(cx, "id")?;
        let href = self.concat.call(cx, route, [target])?;
        let email = row.get_value(cx, "subjectEmail")?;
        let props = [
            Prop::Bound("href", href),
            Prop::Text("className", "hover:underline"),
        ];
        let subject = self.element(cx, self.link, &props, vec![email])?;
        let kind = row.get_value(cx, "type")?;
        let received = row.get_value(cx, "received")?;
        let deadline = row.get_value(cx, "deadline")?;
        let status = row.get::<JsString, _, _>(cx, "status")?.value(cx);
        let raw = row.get::<JsString, _, _>(cx, "status")?.value(cx);
        let label = match RequestField::Status.label(&raw) {
            Some(text) => cx.string(text).upcast(),
            None => cx.undefined().upcast(),
        };
        let control = self.update(cx, row)?;
        Ok((
            privacypages::RequestRow {
                id,
                subject,
                kind,
                received,
                deadline: None,
                status,
                label,
                control,
            },
            deadline,
        ))
    }
}

#[neon::export]
fn privacy_request_table<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let latest = cx.argument::<JsString>(1)?.upcast();
    let prefill = cx.argument::<JsValue>(2)?;
    let components = cx.argument::<JsObject>(3)?;
    let table = RequestList {
        create: components.get(cx, "createElement")?,
        concat: string_concat(cx)?,
        link: components.get_value(cx, "Link")?,
        log: components.get_value(cx, "LogForm")?,
        status: components.get_value(cx, "StatusControl")?,
    };
    let form = table.log_form(cx, prefill, latest)?;
    let mut rows = Vec::new();
    let mut deadlines = Vec::new();
    for index in 0..source.len(cx) {
        let source_row = source.get::<JsObject, _, _>(cx, index)?;
        let (row, deadline) = table.row(cx, source_row)?;
        rows.push(row);
        deadlines.push(deadline);
    }
    // Prepare every row before reading the day counts for the badges.
    for (row, deadline) in rows.iter_mut().zip(deadlines) {
        row.deadline = row_deadline(cx, deadline)?;
    }
    privacypages::request_table(form, rows, |tag, props, key, children| {
        draw_history(cx, table.create, tag, props, key, children)
    })
}
