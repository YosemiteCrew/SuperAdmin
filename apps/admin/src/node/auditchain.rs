use crate::auditchain::{self, Check};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn audit_chain_status(cx: &mut FunctionContext) -> NeonResult<Json<auditchain::Status>> {
    let read = cx.argument::<JsFunction>(0)?;
    auditchain::verify(|check, index| {
        cx.execute_scoped(|mut cx| {
            let name = cx.string(match check {
                Check::InBounds => "inBounds",
                Check::HasHash => "hasHash",
                Check::AnyHash => "anyHash",
                Check::ContentMatches => "contentMatches",
                Check::HasOlder => "hasOlder",
                Check::OlderHasHash => "olderHasHash",
                Check::Genesis => "genesis",
                Check::LinkMatches => "linkMatches",
            });
            let index = cx.number(index as f64);
            let receiver = cx.undefined();
            let result = read.call(
                &mut cx,
                receiver,
                [name.upcast::<JsValue>(), index.upcast()],
            )?;
            Ok(result
                .downcast_or_throw::<JsBoolean, _>(&mut cx)?
                .value(&mut cx))
        })
    })
    .map(Json)
}
