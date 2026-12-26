use crate::requestaddress::{Address, select};
use neon::prelude::*;

#[neon::export]
fn request_address<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let read = cx.argument::<JsFunction>(0)?;
    let slice = cx.argument::<JsFunction>(1)?;
    let receiver = cx.undefined();
    let address = select::<_, neon::result::Throw>(|name| {
        let key = cx.string(name);
        let value = read.call(cx, receiver, [key.upcast::<JsValue>()])?;
        if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
            return Ok(None);
        }
        let text = value.downcast_or_throw::<JsString, _>(cx)?;
        Ok(Some((text, text.to_utf16(cx))))
    })?;
    match address {
        Address::Shared(key) => Ok(cx.string(key)),
        Address::Selected(text, range) => {
            let start = cx.number(range.start as f64);
            let end = cx.number(range.end as f64);
            slice
                .call(
                    cx,
                    receiver,
                    [text.upcast::<JsValue>(), start.upcast(), end.upcast()],
                )?
                .downcast_or_throw(cx)
        }
    }
}
