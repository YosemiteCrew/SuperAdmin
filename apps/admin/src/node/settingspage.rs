use crate::settingspage;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn settings_session_indices(present: Json<Vec<bool>>) -> Json<Vec<usize>> {
    Json(settingspage::session_indices(&present.0))
}

#[neon::export]
fn settings_device_label(verified: Json<Option<usize>>) -> String {
    settingspage::device_label(verified.0)
}

#[neon::export]
fn settings_admin_label(count: f64) -> &'static str {
    settingspage::admin_label(count)
}

#[neon::export]
fn settings_bootstrap_placeholder(count: f64) -> Json<Option<&'static str>> {
    Json(settingspage::bootstrap_placeholder(count))
}

type Slot<'a> = Handle<'a, JsValue>;

struct Renderer<'a> {
    create: Handle<'a, JsFunction>,
    link: Slot<'a>,
    sign_out: Handle<'a, JsFunction>,
}
impl<'a> Renderer<'a> {
    fn render(
        &self,
        cx: &mut FunctionContext<'a>,
        item: settingspage::Item<Slot<'a>>,
    ) -> JsResult<'a, JsValue> {
        use settingspage::Item;
        let (tag, props, key, children) = match item {
            Item::Text(s) => return Ok(cx.string(s).upcast()),
            Item::Value(value) => return Ok(value),
            Item::Element {
                tag,
                props,
                key,
                children,
            } => (tag, props, key, children),
        };
        let component = if tag == "Link" {
            self.link
        } else {
            cx.string(tag).upcast()
        };
        let attrs = cx.empty_object();
        for (name, value) in props {
            let text = cx.string(value);
            attrs.set(cx, name, text)?;
        }
        if let Some(key) = key {
            attrs.set(cx, "key", key)?;
        }
        if tag == "form" {
            attrs.set(cx, "action", self.sign_out)?;
        }
        let mut args = vec![component, attrs.upcast()];
        for child in children {
            args.push(self.render(cx, child)?);
        }
        let receiver = cx.undefined();
        self.create.call(cx, receiver, args)
    }
}

fn system_rows<'a>(
    cx: &mut FunctionContext<'a>,
    source: Handle<'a, JsArray>,
) -> NeonResult<Vec<(Slot<'a>, Slot<'a>)>> {
    let mut rows = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let label = row.get_value(cx, "label")?;
        let value = row.get_value(cx, "value")?;
        rows.push((label, value));
    }
    Ok(rows)
}

#[neon::export]
fn settings_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let renderer = Renderer {
        create: cx.argument::<JsFunction>(0)?,
        link: cx.argument::<JsValue>(1)?,
        sign_out: cx.argument::<JsFunction>(2)?,
    };
    let source = cx.argument::<JsArray>(3)?;
    let fields = cx.argument::<JsObject>(4)?;
    let view = settingspage::page(settingspage::Settings {
        email: fields.get_value(cx, "email")?,
        profile: fields.get_value(cx, "profile")?,
        change_email: fields.get_value(cx, "changeEmail")?,
        theme: fields.get_value(cx, "theme")?,
        device: fields.get_value(cx, "device")?,
        sessions: fields.get_value(cx, "sessions")?,
        system: system_rows(cx, source)?,
        count: fields.get_value(cx, "count")?,
        label: fields.get_value(cx, "label")?,
        bootstrap: fields.get_value(cx, "bootstrap")?,
        timeline: fields.get_value(cx, "timeline")?,
    });
    renderer.render(cx, view)
}
