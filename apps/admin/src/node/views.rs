use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};

#[neon::export]
fn missing_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let standalone = cx.argument::<JsBoolean>(0)?.value(cx);
    let create = cx.argument::<JsFunction>(1)?;
    let link = cx.argument::<JsValue>(2)?;
    crate::views::missing_page(standalone, |tag, props, children| {
        let component = if tag == "Link" {
            link
        } else {
            cx.string(tag).upcast()
        };
        render(cx, create, component, props, None, children)
    })
}

pub(super) fn render<'a>(
    cx: &mut FunctionContext<'a>,
    create: Handle<'a, JsFunction>,
    component: Handle<'a, JsValue>,
    props: impl serde::Serialize,
    key: Option<Handle<'a, JsValue>>,
    children: Vec<Handle<'a, JsValue>>,
) -> JsResult<'a, JsValue> {
    let props = Json(props).try_into_js(cx)?;
    if let Some(key) = key {
        props
            .downcast_or_throw::<JsObject, _>(cx)?
            .set(cx, "key", key)?;
    }
    let mut args = vec![component, props.upcast()];
    args.extend(children);
    let receiver = cx.undefined();
    create.call(cx, receiver, args)
}

#[neon::export]
fn dashboard_loading<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let create = cx.argument::<JsFunction>(0)?;
    crate::views::dashboard_loading(|tag, props, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn note_history<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let format_time = cx.argument::<JsFunction>(1)?;
    let create = cx.argument::<JsFunction>(2)?;
    let receiver = cx.undefined();
    let mut notes = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let id = row.get_value(cx, "id")?;
        let author = row.get_value(cx, "actorEmail")?;
        let at = row.get_value(cx, "at")?;
        let time = format_time.call(cx, receiver, [at])?;
        let content = row.get_value(cx, "content")?;
        notes.push(crate::views::Note {
            id,
            author,
            time,
            content,
        });
    }
    crate::views::note_history(notes, |tag, props, key, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, key, children)
    })
}

#[neon::export]
fn consent_badges<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let create = cx.argument::<JsFunction>(0)?;
    let fields = crate::views::consent_badges(|tag, props| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, None, vec![])
    })?;
    super::export_row(cx, fields)
}

#[neon::export]
fn consent_trail<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let source = cx.argument::<JsArray>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let mut events = Vec::new();
    for index in 0..source.len(cx) {
        let row = source.get::<JsObject, _, _>(cx, index)?;
        let policy = row.get_value(cx, "policyVersion")?;
        let missing = policy.is_a::<JsNull, _>(cx) || policy.is_a::<JsUndefined, _>(cx);
        events.push(crate::views::ConsentRow {
            id: row.get_value(cx, "id")?,
            time: row.get_value(cx, "time")?,
            category: row.get_value(cx, "category")?,
            decision: row.get_value(cx, "decision")?,
            source: row.get_value(cx, "source")?,
            policy: (!missing).then_some(policy),
        });
    }
    crate::views::consent_trail(events, |tag, props, key, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, key, children)
    })
}

// Match the register's original attribute order in server-rendered HTML.
struct RegisterProps(serde_json::Value);

impl serde::Serialize for RegisterProps {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Some(fields) = self.0.as_object().filter(|fields| fields.len() > 1) else {
            return self.0.serialize(serializer);
        };
        let mut fields: Vec<_> = fields.iter().collect();
        fields.sort_by_key(|(name, _)| match name.as_str() {
            "action" | "method" | "type" => 0,
            "className" => 1,
            _ => 2,
        });
        serializer.collect_map(fields)
    }
}

#[neon::export]
fn consent_register<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use crate::views::{ConsentRegister, ConsentResults, ConsentSubject};
    let data = cx.argument::<JsObject>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let message = data.get_value(cx, "empty")?;
    let results = if message.is_a::<JsNull, _>(cx) {
        let source = data.get::<JsArray, _, _>(cx, "subjects")?;
        let mut subjects = Vec::new();
        for index in 0..source.len(cx) {
            let row = source.get::<JsObject, _, _>(cx, index)?;
            let reference = row.get_value(cx, "reference")?;
            subjects.push(ConsentSubject {
                id: row.get_value(cx, "id")?,
                name: row.get_value(cx, "name")?,
                reference: (!reference.is_a::<JsNull, _>(cx)).then_some(reference),
                analytics: row.get_value(cx, "analytics")?,
                marketing: row.get_value(cx, "marketing")?,
                updated: row.get_value(cx, "updated")?,
                history: row.get_value(cx, "history")?,
            });
        }
        ConsentResults::Subjects(subjects)
    } else {
        ConsentResults::Empty(message)
    };
    let next = data.get_value(cx, "next")?;
    let register = ConsentRegister {
        icon: data.get_value(cx, "icon")?,
        input: data.get_value(cx, "input")?,
        results,
        next: (!next.is_a::<JsNull, _>(cx)).then_some(next),
    };
    crate::views::consent_register(register, |tag, props, key, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, RegisterProps(props), key, children)
    })
}

#[neon::export]
fn consent_detail<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let data = cx.argument::<JsObject>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let facts = data.get_value(cx, "latest")?;
    let latest = if facts.is_a::<JsNull, _>(cx) {
        None
    } else {
        let event = facts.downcast_or_throw::<JsObject, _>(cx)?;
        Some([
            event.get_value(cx, "decision")?,
            event.get_value(cx, "policy")?,
        ])
    };
    let count = data.get::<JsNumber, _, _>(cx, "count")?.value(cx);
    if !((0.0..=f64::from(u32::MAX)).contains(&count) && count.fract() == 0.0) {
        return cx.throw_range_error("Invalid history length");
    }
    let detail = crate::views::ConsentDetail {
        back: data.get_value(cx, "back")?,
        header: data.get_value(cx, "header")?,
        states: [
            data.get_value(cx, "analytics")?,
            data.get_value(cx, "marketing")?,
        ],
        latest,
        reason: [
            data.get_value(cx, "lock")?,
            cx.string("Why read-only").upcast(),
        ],
        count: count as u32,
        trail: data.get_value(cx, "trail")?,
    };
    crate::views::consent_detail(detail, |tag, props, children| {
        let component = cx.string(tag).upcast();
        render(cx, create, component, props, None, children)
    })
}

#[neon::export]
fn consent_heading<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use crate::views::AccountLabel;
    let data = cx.argument::<JsObject>(0)?;
    let create = cx.argument::<JsFunction>(1)?;
    let account = data.get_value(cx, "account")?;
    let status = if account.is_a::<JsNull, _>(cx) {
        AccountLabel::Unlinked(data.get_value(cx, "unlinked")?)
    } else {
        AccountLabel::Linked(account)
    };
    crate::views::consent_heading(
        data.get_value(cx, "initials")?,
        data.get_value(cx, "title")?,
        data.get_value(cx, "consentId")?,
        status,
        |tag, props, children| {
            let component = cx.string(tag).upcast();
            render(cx, create, component, props, None, children)
        },
    )
}
