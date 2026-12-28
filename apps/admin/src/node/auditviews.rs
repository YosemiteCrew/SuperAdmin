use crate::auditviews::{self, Banner, Row};
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn audit_view_banner(cx: &mut FunctionContext) -> NeonResult<Json<Option<Banner>>> {
    let read = cx.argument::<JsFunction>(0)?;
    let this = cx.undefined();
    auditviews::banner(|fact| {
        let key = cx.string(fact);
        Ok(read
            .call(cx, this, [key.upcast()])?
            .downcast_or_throw::<JsBoolean, _>(cx)?
            .value(cx))
    })
    .map(Json)
}

#[neon::export]
fn audit_view_reasons() -> Json<([(&'static str, &'static str); 2], &'static str)> {
    Json((auditviews::REASONS, auditviews::MISSING))
}

#[neon::export]
fn audit_view_wording(partial: bool, singular: bool) -> &'static str {
    auditviews::wording(partial, singular)
}

#[neon::export]
fn audit_view_empty(timeline: bool, size: f64) -> Option<&'static str> {
    auditviews::empty(timeline, size)
}

#[neon::export]
fn audit_view_row(level: Option<String>, timeline: bool, show_target: bool) -> Json<Row> {
    Json(auditviews::row(level.as_deref(), timeline, show_target))
}

#[neon::export]
fn audit_view_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use auditviews::Attribute::*;
    use neon::types::extract::TryIntoJs;
    let (Json(data), create, components, fields, href) = cx.args::<(
        Json<auditviews::History>,
        Handle<JsFunction>,
        Handle<JsObject>,
        Handle<JsObject>,
        Handle<JsFunction>,
    )>()?;
    let receiver = cx.undefined();
    auditviews::history(data, |tag, attributes, children| {
        let props = cx.empty_object();
        for &(name, ref attr) in attributes {
            let value = match attr {
                Text(s) => cx.string(*s).upcast(),
                Flag(enabled) => cx.boolean(*enabled).upcast(),
                Field(field) => fields.get_value(cx, *field)?,
                Parts(values) => Json(values).try_into_js(cx)?.upcast(),
                Destination(page) => {
                    let number = cx.number(*page);
                    href.call(cx, receiver, [number.upcast::<JsValue>()])?
                }
            };
            props.set(cx, name, value)?;
        }
        let component = match tag {
            "Text" => return props.get_value(cx, "children"),
            "Search" | "Calendar" | "Integrity" | "Export" | "Table" | "Link" => {
                components.get_value(cx, tag)?
            }
            _ => cx.string(tag).upcast(),
        };
        let mut args = vec![component, props.upcast()];
        args.extend(children);
        create.call(cx, receiver, args)
    })
}
