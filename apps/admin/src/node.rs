use crate::{consent, csv};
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

#[neon::export]
fn parse_consent_submission(cx: &mut FunctionContext) -> NeonResult<Json<Data>> {
    let body = cx.argument::<JsValue>(0)?;
    if body.is_a::<JsNull, _>(cx) || body.is_a::<JsUndefined, _>(cx) {
        return cx.throw_type_error("Missing consent document");
    }
    let Ok(body) = body.downcast::<JsObject, _>(cx) else {
        return Ok(Json(Data::Null));
    };
    let mut input = json!({});
    for key in ["consentId", "source", "email", "userId", "policyVersion"] {
        let field = body.get_value(cx, key)?;
        input[key] = json!(string(cx, field));
    }
    let items = body.get_value(cx, "decisions")?;
    input["decisions"] = read_decisions(cx, items)?;
    let agent = cx.argument_opt(1).and_then(|v| string(cx, v));
    Ok(Json(json!(consent::parse(&input, agent.as_deref()))))
}
