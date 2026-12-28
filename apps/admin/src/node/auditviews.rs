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

fn paint<'a, 'b>(
    cx: &'b mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    fields: Handle<'a, JsObject>,
    page: Option<(Handle<'a, JsObject>, Handle<'a, JsFunction>)>,
) -> impl FnMut(
    &'static str,
    auditviews::Attributes<'_>,
    Vec<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue>
+ 'b {
    use auditviews::Attribute::*;
    use neon::types::extract::TryIntoJs;
    let receiver = cx.undefined();
    move |tag, attributes, children| {
        let props = cx.empty_object();
        for &(name, ref attr) in attributes {
            let value = match attr {
                Text(s) => cx.string(*s).upcast(),
                Flag(enabled) => cx.boolean(*enabled).upcast(),
                Field(field) => fields.get_value(cx, *field)?,
                Parts(values) => Json(values).try_into_js(cx)?.upcast(),
                Destination(number) => {
                    let Some((_, href)) = page else {
                        return cx.throw_error("Unexpected page link");
                    };
                    let number = cx.number(*number);
                    href.call(cx, receiver, [number.upcast::<JsValue>()])?
                }
            };
            props.set(cx, name, value)?;
        }
        let component = match tag {
            "Text" => return props.get_value(cx, "children"),
            "Search" | "Calendar" | "Integrity" | "Export" | "Table" | "Link" => {
                let Some((components, _)) = page else {
                    return cx.throw_error("Unexpected page component");
                };
                components.get_value(cx, tag)?
            }
            _ => cx.string(tag).upcast(),
        };
        let mut args = vec![component, props.upcast()];
        args.extend(children);
        create.call(cx, receiver, args)
    }
}

#[neon::export]
fn audit_view_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (Json(data), create, components, fields, href) = cx.args::<(
        Json<auditviews::History>,
        Handle<JsFunction>,
        Handle<JsObject>,
        Handle<JsObject>,
        Handle<JsFunction>,
    )>()?;
    auditviews::history(data, paint(cx, create, fields, Some((components, href))))
}

#[neon::export]
fn audit_view_entries<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (timeline, size, custom, create, fields) =
        cx.args::<(bool, f64, bool, Handle<JsFunction>, Handle<JsObject>)>()?;
    auditviews::entries(timeline, size, custom, &mut paint(cx, create, fields, None))
}

#[neon::export]
fn audit_view_entry<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let (level, timeline, show_target, create, fields) = cx.args::<(
        Option<String>,
        bool,
        bool,
        Handle<JsFunction>,
        Handle<JsObject>,
    )>()?;
    auditviews::entry(
        level.as_deref(),
        timeline,
        show_target,
        &mut paint(cx, create, fields, None),
    )
}
