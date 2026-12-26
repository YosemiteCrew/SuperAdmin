use crate::bulkusers::{self, Action, Counts, Observation, Outcome, Step};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn bulk_user_targets<'a>(
    cx: &mut FunctionContext<'a>,
    action: Json<Action>,
    limit: f64,
) -> JsResult<'a, JsArray> {
    let actor = cx.argument::<JsString>(2)?;
    let input = cx.argument::<JsValue>(3)?;
    let result = cx.empty_array();
    let Ok(ids) = input.downcast::<JsArray, _>(cx) else {
        return Ok(result);
    };
    let targets = bulkusers::selection(ids.len(cx), limit as u32, |index| {
        let value = ids.get_value(cx, index)?;
        // Keep the original handle and compare UTF-16 units, including lone surrogates.
        Ok(value
            .downcast::<JsString, _>(cx)
            .ok()
            .map(|id| (id.to_utf16(cx), id)))
    })?;
    for (index, id) in targets.into_iter().enumerate() {
        let target = cx.empty_object();
        let step = bulkusers::first(action.0, id.strict_equals(cx, actor));
        target.set(cx, "id", id)?;
        target.prop(cx, "step").set(Json(step))?;
        result.set(cx, index as u32, target)?;
    }
    Ok(result)
}

#[neon::export]
fn bulk_user_next(cx: &mut FunctionContext, step: Json<Step>) -> NeonResult<Json<Step>> {
    let value = cx.argument::<JsValue>(1)?;
    let observation = if value.is_a::<JsNumber, _>(cx) {
        Observation::Number
    } else if let Ok(flag) = value.downcast::<JsBoolean, _>(cx) {
        if flag.value(cx) {
            Observation::Yes
        } else {
            Observation::No
        }
    } else {
        Observation::Other
    };
    Ok(Json(step.0.after(observation)))
}

#[neon::export]
fn bulk_user_counts(outcomes: Json<Vec<Outcome>>) -> Json<Counts> {
    Json(bulkusers::count(outcomes.0))
}
