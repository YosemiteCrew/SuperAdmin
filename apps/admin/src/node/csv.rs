use crate::csv;
use neon::prelude::*;
use neon::types::buffer::TypedArray;

fn result<'a>(
    cx: &mut FunctionContext<'a>,
    header: Vec<u16>,
    body: Vec<u16>,
) -> JsResult<'a, JsString> {
    let len = header.len() + body.len();
    if len == 0 {
        return Ok(cx.string(""));
    }
    let mut buffer = cx.buffer(len * 2)?;
    let units = header.into_iter().chain(body);
    let (pairs, _) = buffer.as_mut_slice(cx).as_chunks_mut::<2>();
    for (bytes, unit) in pairs.iter_mut().zip(units) {
        *bytes = unit.to_le_bytes();
    }
    let encoding = cx.string("utf16le");
    buffer
        .get::<JsFunction, _, _>(cx, "toString")?
        .call(cx, buffer, [encoding.upcast()])?
        .downcast_or_throw(cx)
}

#[neon::export]
fn escape_csv_field<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let field = cx.argument::<JsString>(0)?.to_utf16(cx);
    let mut output = Vec::with_capacity(field.len());
    csv::append(&mut output, field.iter().copied());
    result(cx, Vec::new(), output)
}

enum Columns<'a> {
    Fixed(u32),
    Mapped(Handle<'a, JsFunction>),
}

impl Columns<'_> {
    fn entry<'a>(
        &self,
        cx: &mut impl Context<'a>,
        array: &JsArray,
        index: u32,
    ) -> NeonResult<Option<Handle<'a, JsValue>>> {
        // Array.map checks for a hole before calling a getter that may remove itself.
        if let Self::Mapped(has) = self {
            let args = [array.as_value(cx), cx.number(index).upcast()];
            let receiver = cx.undefined();
            let present = has
                .call(cx, receiver, args)?
                .downcast_or_throw::<JsBoolean, _>(cx)?;
            if !present.value(cx) {
                return Ok(None);
            }
        }
        array.get_value(cx, index).map(Some)
    }

    fn append_row<'a>(
        &self,
        cx: &mut impl Context<'a>,
        row: &JsArray,
        output: &mut Vec<u16>,
    ) -> NeonResult<()> {
        let count = row.len(cx);
        if let Self::Fixed(expected) = self
            && count != *expected
        {
            return cx.throw_type_error("Unexpected number of columns");
        }
        for column in 0..count {
            if column != 0 {
                output.push(u16::from(b','));
            }
            let Some(value) = self.entry(cx, row, column)? else {
                continue;
            };
            let text = match self {
                Self::Fixed(_) => value.downcast_or_throw::<JsString, _>(cx)?,
                Self::Mapped(_) => value.to_string(cx)?,
            };
            csv::append(output, text.to_utf16(cx).iter().copied());
        }
        Ok(())
    }

    fn body<'a>(
        &self,
        cx: &mut FunctionContext<'a>,
        rows: Handle<'a, JsArray>,
    ) -> NeonResult<Vec<u16>> {
        let mut output = Vec::new();
        for index in 0..rows.len(cx) {
            cx.execute_scoped(|mut cx| -> NeonResult<()> {
                output.push(u16::from(b'\n'));
                let Some(row) = self.entry(&mut cx, &rows, index)? else {
                    return Ok(());
                };
                let row = row.downcast_or_throw::<JsArray, _>(&mut cx)?;
                self.append_row(&mut cx, &row, &mut output)
            })?;
        }
        Ok(output)
    }
}

#[neon::export]
fn rows_to_csv<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let headers = cx.argument::<JsArray>(0)?;
    let rows = cx.argument::<JsArray>(1)?;
    let has = cx
        .global::<JsObject>("Reflect")?
        .get::<JsFunction, _, _>(cx, "has")?;
    let rows = Columns::Mapped(has).body(cx, rows)?;
    let separator = cx.string(",");
    let header = headers
        .get::<JsFunction, _, _>(cx, "join")?
        .call(cx, headers, [separator.upcast()])?
        .downcast_or_throw::<JsString, _>(cx)?
        .to_utf16(cx);
    result(cx, header, rows)
}

#[neon::export]
fn users_csv<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let rows = cx.argument::<JsArray>(0)?;
    let rows = Columns::Fixed(5).body(cx, rows)?;
    result(cx, csv::USERS_HEADER.encode_utf16().collect(), rows)
}

#[neon::export]
fn audit_csv<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsString> {
    let rows = cx.argument::<JsArray>(0)?;
    let rows = Columns::Fixed(6).body(cx, rows)?;
    result(cx, csv::AUDIT_HEADER.encode_utf16().collect(), rows)
}
