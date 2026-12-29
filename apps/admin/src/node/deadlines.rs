use crate::deadlines;
use neon::prelude::*;

#[neon::export]
fn compute_due_at_ms(received_at: f64, months: f64) -> f64 {
    deadlines::compute_due_at_ms(received_at, months)
}

#[neon::export]
fn partition_data_requests<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsArray> {
    let rows = cx.argument::<JsArray>(0)?;
    let ordered = deadlines::partition_data_requests(rows.len(cx), |index| {
        let row = rows.get::<JsObject, _, _>(cx, index)?;
        let status = row.get_value(cx, "status")?;
        NeonResult::Ok((row, super::string(cx, status)))
    })?;
    let result = JsArray::new(cx, ordered.len());
    for (index, row) in ordered.into_iter().enumerate() {
        result.set(cx, index as u32, row)?;
    }
    Ok(result)
}
