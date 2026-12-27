mod access;
mod account_export;
mod accountpolicy;
mod accountreport;
mod actionguard;
mod adminpage;
mod adoption;
mod analyticspage;
mod ap;
mod approvals;
mod audit_query;
mod auditchain;
mod auditdownload;
mod auditevent;
mod auditviews;
mod authroute;
mod bulkusers;
mod businesses;
mod campaign;
mod caseload;
mod clips;
mod compose;
mod connections;
mod consentpages;
mod consentwrite;
mod contactlinks;
mod corroboration;
mod crmpages;
mod dashboard;
mod deadlines;
mod directory;
mod directorysearch;
mod documentview;
mod downloads;
mod evaluation;
mod forbidden;
mod health;
mod healthpage;
mod history;
mod inbox;
mod intake;
mod invitations;
mod inviteactions;
mod invitepages;
mod leadstatus;
mod ledger;
mod licenseaccess;
mod licenseactions;
mod mailverification;
mod messages;
mod notifications;
mod orgactions;
mod organizationpage;
mod orgdetail;
mod orgindicators;
mod orgmembers;
mod orgnotes;
mod platformrequest;
mod privacypages;
mod profile;
mod publicintake;
mod publishing;
mod recipients;
mod reels;
mod requestactions;
mod requestaddress;
mod requestflag;
mod scheduled;
mod session;
mod sessiontable;
mod settings;
mod settingspage;
mod shellpages;
mod signinview;
mod signout;
mod social;
mod socialcards;
mod socialconfig;
mod socialpage;
mod socialstore;
mod statistics;
mod subject;
mod subjectworkflow;
mod systemsettings;
mod systemstatus;
mod useractions;
mod userpages;
mod views;
mod webhookpath;
mod website;
use crate::{audit, consent, contact, csv, organizations, signals, users};
use neon::prelude::*;
use neon::types::extract::Json;
use serde_json::{Value as Data, json};

#[neon::export]
fn escape_csv_field(value: String) -> String {
    let mut output = String::new();
    csv::push_field(&mut output, &value);
    output
}

#[neon::export]
fn rows_to_csv(headers: Json<Vec<String>>, rows: Json<Vec<Vec<String>>>) -> String {
    csv::encode(headers.0.join(","), rows.0)
}

fn fields<const N: usize>(rows: &[[String; N]]) -> impl Iterator<Item = [&str; N]> {
    rows.iter().map(|row| row.each_ref().map(String::as_str))
}

#[neon::export]
fn users_csv(rows: Json<Vec<[String; 5]>>) -> String {
    csv::users(fields(&rows.0))
}

#[neon::export]
fn audit_csv(rows: Json<Vec<[String; 6]>>) -> String {
    csv::audit(fields(&rows.0))
}

fn string(cx: &mut FunctionContext, value: Handle<JsValue>) -> Option<String> {
    value.downcast::<JsString, _>(cx).ok().map(|s| s.value(cx))
}

fn read_decisions(cx: &mut FunctionContext, value: Handle<JsValue>) -> NeonResult<Data> {
    let Ok(items) = value.downcast::<JsArray, _>(cx) else {
        return Ok(Data::Null);
    };
    let count = items.len(cx);
    if count as usize > consent::MAX_DECISIONS {
        return Ok(Data::Null);
    }
    let mut decisions = Vec::new();
    for index in 0..count {
        let item = items.get_value(cx, index)?;
        let Ok(object) = item.downcast::<JsObject, _>(cx) else {
            return Ok(Data::Null);
        };
        let category = object.get_value(cx, "category")?;
        let granted = object.get_value(cx, "granted")?;
        decisions.push(json!({
            "category": string(cx, category),
            "granted": granted.downcast::<JsBoolean, _>(cx).ok().map(|v| v.value(cx)),
        }));
    }
    Ok(Data::Array(decisions))
}

fn document<'cx>(cx: &mut FunctionContext<'cx>) -> NeonResult<Option<Handle<'cx, JsObject>>> {
    let body = cx.argument::<JsValue>(0)?;
    if body.is_a::<JsNull, _>(cx) || body.is_a::<JsUndefined, _>(cx) {
        return cx.throw_type_error("Missing submission document");
    }
    Ok(body.downcast::<JsObject, _>(cx).ok())
}

fn fields_from_document(
    cx: &mut FunctionContext,
    body: Handle<JsObject>,
    keys: &[&str],
) -> NeonResult<Data> {
    let mut input = json!({});
    for &key in keys {
        let field = body.get_value(cx, key)?;
        if !field.is_a::<JsNull, _>(cx) && !field.is_a::<JsUndefined, _>(cx) {
            input[key] = string(cx, field).map_or(Data::Bool(false), Data::String);
        }
    }
    Ok(input)
}

#[neon::export]
fn parse_consent_submission(cx: &mut FunctionContext) -> NeonResult<Json<Data>> {
    let Some(body) = document(cx)? else {
        return Ok(Json(Data::Null));
    };
    let mut input = fields_from_document(
        cx,
        body,
        &["consentId", "source", "email", "userId", "policyVersion"],
    )?;
    let items = body.get_value(cx, "decisions")?;
    input["decisions"] = read_decisions(cx, items)?;
    let agent = cx.argument_opt(1).and_then(|v| string(cx, v));
    Ok(Json(json!(consent::parse(&input, agent.as_deref()))))
}

#[neon::export]
fn contact_limits() -> Json<contact::Limits> {
    Json(contact::LIMITS)
}

#[neon::export]
fn parse_contact(cx: &mut FunctionContext) -> NeonResult<Json<Data>> {
    let Some(body) = document(cx)? else {
        return Ok(Json(Data::Null));
    };
    let mut input = fields_from_document(
        cx,
        body,
        &[
            "email",
            "name",
            "fullName",
            "company",
            "phone",
            "subject",
            "type",
            "message",
            "sourceUrl",
            "sourceRequestId",
        ],
    )?;
    let opted_in = body.get_value(cx, "newsletterConsent")?;
    input["newsletterConsent"] = Data::Bool(
        opted_in
            .downcast::<JsBoolean, _>(cx)
            .is_ok_and(|v| v.value(cx)),
    );
    Ok(Json(json!(contact::parse(&input))))
}

#[neon::export]
fn is_honeypot_tripped(cx: &mut FunctionContext) -> NeonResult<bool> {
    let Some(body) = document(cx)? else {
        return Ok(false);
    };
    let value = body.get_value(cx, "website")?;
    Ok(contact::filled_website(string(cx, value).as_deref()))
}

fn number(cx: &mut FunctionContext, value: Handle<JsValue>) -> Option<f64> {
    value.downcast::<JsNumber, _>(cx).ok().map(|n| n.value(cx))
}

fn audit_filter(cx: &mut FunctionContext, options: Handle<JsObject>) -> NeonResult<audit::Filter> {
    let action = options.get_value(cx, "action")?;
    let search = options.get_value(cx, "search")?;
    let from = options.get_value(cx, "from")?;
    let to = options.get_value(cx, "to")?;
    Ok(audit::Filter::new(
        string(cx, action),
        &string(cx, search).unwrap_or_default(),
        number(cx, from),
        number(cx, to),
    ))
}

fn matches_event(
    cx: &mut FunctionContext,
    filter: &audit::Filter,
    event: Handle<JsObject>,
) -> NeonResult<bool> {
    let action = event.get::<JsString, _, _>(cx, "action")?.value(cx);
    let at = event.get::<JsNumber, _, _>(cx, "at")?.value(cx);
    if !filter.includes(&action, at) {
        return Ok(false);
    }
    if filter.search.is_empty() {
        return Ok(true);
    }
    let actor = event.get::<JsString, _, _>(cx, "actorEmail")?.value(cx);
    let target = event.get::<JsString, _, _>(cx, "targetId")?.value(cx);
    let label = event.get_value(cx, "targetLabel")?;
    let label = if label.is_a::<JsNull, _>(cx) || label.is_a::<JsUndefined, _>(cx) {
        String::new()
    } else {
        label.to_string(cx)?.value(cx)
    };
    Ok(filter.matches_text(&actor, &label, &target))
}

#[neon::export]
fn filter_audit_events<'cx>(cx: &mut FunctionContext<'cx>) -> JsResult<'cx, JsArray> {
    let events = cx.argument::<JsArray>(0)?;
    let options = cx.argument::<JsObject>(1)?;
    let filter = audit_filter(cx, options)?;
    let output = cx.empty_array();
    let mut next = 0u32;
    for index in 0..events.len(cx) {
        let event = events.get::<JsObject, _, _>(cx, index)?;
        if matches_event(cx, &filter, event)? {
            output.set(cx, next, event)?;
            next += 1;
        }
    }
    Ok(output)
}

#[neon::export]
fn audit_search(value: String) -> String {
    audit::search_literal(&value)
}

#[neon::export]
fn audit_page<'cx>(
    cx: &mut FunctionContext<'cx>,
    total: f64,
    requested: f64,
    size: f64,
) -> JsResult<'cx, JsObject> {
    let page = audit::page(total, requested, size);
    let output = cx.empty_object();
    for (name, value) in [
        ("page", page.number),
        ("totalPages", page.pages),
        ("start", page.start),
        ("end", page.end),
    ] {
        let number = cx.number(value);
        output.set(cx, name, number)?;
    }
    Ok(output)
}

#[neon::export]
fn business_state(active: bool, verified: bool) -> String {
    organizations::state(active, verified).into()
}

#[neon::export]
fn organization_filter(value: String) -> String {
    organizations::parse_filter(&value).into()
}

#[neon::export]
fn matching_organizations(
    rows: Json<Vec<organizations::Business>>,
    state: String,
    search: String,
) -> Json<Vec<usize>> {
    Json(organizations::matching(&rows.0, &state, &search))
}

#[neon::export]
fn count_organizations(rows: Json<Vec<organizations::Business>>) -> Json<organizations::Counts> {
    Json(organizations::counts(&rows.0))
}

#[neon::export]
fn approval_order(created: Json<Vec<Option<i64>>>) -> Json<Vec<usize>> {
    Json(organizations::oldest_first(&created.0))
}

#[neon::export]
fn business_wait(created: f64, now: f64) -> String {
    organizations::waiting_label(created, now)
}

#[neon::export]
fn user_filter(value: String) -> String {
    users::parse_filter(&value).into()
}

#[neon::export]
fn user_methods(filter: String) -> Json<Option<&'static [&'static str]>> {
    Json(users::methods(&filter))
}

#[neon::export]
fn is_mobile_app_user(methods: Json<Vec<String>>) -> bool {
    users::is_mobile(&methods.0)
}

#[neon::export]
fn request_signals(subject: String, message: String) -> Json<Vec<signals::Signal>> {
    Json(signals::detect(&subject, &message))
}

#[neon::export]
fn request_link(cx: &mut FunctionContext) -> NeonResult<Json<[Option<String>; 2]>> {
    let params = cx.argument::<JsObject>(0)?;
    let id = params.get_value(cx, "fromContact")?;
    let kind = params.get_value(cx, "type")?;
    Ok(Json([
        string(cx, id).filter(|v| signals::valid_contact_id(v)),
        string(cx, kind).filter(|v| signals::valid_request_type(v)),
    ]))
}

fn iso<'a>(cx: &mut FunctionContext<'a>, value: Handle<'a, JsValue>) -> JsResult<'a, JsValue> {
    let date = value.downcast_or_throw::<JsObject, _>(cx)?;
    date.get::<JsFunction, _, _>(cx, "toISOString")?
        .call(cx, date, [])
}

fn property<'a>(
    cx: &mut FunctionContext<'a>,
    value: Handle<'a, JsValue>,
    key: &str,
) -> JsResult<'a, JsValue> {
    if let Ok(object) = value.downcast::<JsObject, _>(cx) {
        return object.get_value(cx, key);
    }
    if let Ok(function) = value.downcast::<JsFunction, _>(cx) {
        return function.get_value(cx, key);
    }
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        let kind = value.to_string(cx)?.value(cx);
        return cx.throw_type_error(format!(
            "Cannot read properties of {kind} (reading '{key}')"
        ));
    }
    cx.global::<JsFunction>("Object")?
        .construct(cx, [value])?
        .get_value(cx, key)
}

fn export_row<'a>(
    cx: &mut FunctionContext<'a>,
    fields: Vec<(&str, Handle<'a, JsValue>)>,
) -> JsResult<'a, JsObject> {
    let object = cx.global::<JsFunction>("Object")?;
    let define = object.get::<JsFunction, _, _>(cx, "defineProperty")?;
    let null = cx.null();
    let descriptor = object
        .get::<JsFunction, _, _>(cx, "create")?
        .call(cx, object, [null.upcast()])?
        .downcast_or_throw::<JsObject, _>(cx)?;
    for flag in ["enumerable", "writable", "configurable"] {
        descriptor.prop(cx, flag).set(true)?;
    }
    let result = cx.empty_object();
    for (name, value) in fields {
        descriptor.set(cx, "value", value)?;
        let key = cx.string(name);
        define.call(
            cx,
            object,
            [result.upcast(), key.upcast(), descriptor.upcast()],
        )?;
    }
    Ok(result)
}
