use crate::orgdetail;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn org_detail_plan(cx: &mut FunctionContext) -> NeonResult<Json<orgdetail::Plan>> {
    let demo = cx.argument::<JsValue>(0)?;
    let checks = cx.argument::<JsValue>(1)?;
    let environment = cx.argument::<JsString>(2)?.value(cx);
    Ok(Json(orgdetail::plan(
        &super::string(cx, demo).unwrap_or_default(),
        &super::string(cx, checks).unwrap_or_default(),
        &environment,
    )))
}

#[neon::export]
fn org_top_actions(entries: Json<Vec<(usize, usize)>>) -> Json<Vec<(usize, usize)>> {
    Json(orgdetail::top_actions(&entries.0))
}

fn frequencies<'a>(
    cx: &mut FunctionContext<'a>,
    rows: Handle<'a, JsArray>,
) -> NeonResult<Vec<orgdetail::Frequency<Handle<'a, JsValue>>>> {
    let mut actions = Vec::new();
    for index in 0..rows.len(cx) {
        let row = rows.get::<JsObject, _, _>(cx, index)?;
        let key = row.get_value(cx, "action")?;
        let label = match super::string(cx, key) {
            Some(action) => {
                let name = crate::audit::labels::action_label(&action);
                if name == action {
                    key
                } else {
                    cx.string(name).upcast()
                }
            }
            None => key,
        };
        actions.push(orgdetail::Frequency {
            key,
            label,
            count: row.get_value(cx, "count")?,
        });
    }
    Ok(actions)
}

#[neon::export]
fn org_activity_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use neon::types::extract::TryIntoJs;
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let timeline = cx.argument::<JsValue>(2)?;
    let fields = cx.argument::<JsObject>(3)?;
    let name = fields.get_value(cx, "name")?;
    let heading = fields.get_value(cx, "heading")?;
    let rows = fields.get::<JsArray, _, _>(cx, "actions")?;
    let page = orgdetail::Activity {
        href: fields.get::<JsString, _, _>(cx, "href")?.value(cx),
        name: (!name.is_a::<JsNull, _>(cx) && !name.is_a::<JsUndefined, _>(cx)).then_some(name),
        heading: (!heading.is_a::<JsNull, _>(cx)).then_some(heading),
        limit: fields.get_value(cx, "limit")?,
        actions: frequencies(cx, rows)?,
    };
    orgdetail::activity(page, &mut |tag, props, key, children| {
        let element = match tag {
            "Text" => return Json(props).try_into_js(cx),
            "Link" => link,
            "Timeline" => {
                let attrs = Json(props)
                    .try_into_js(cx)?
                    .downcast_or_throw::<JsObject, _>(cx)?;
                let events = fields.get_value(cx, "events")?;
                attrs.set(cx, "events", events)?;
                let receiver = cx.undefined();
                return create.call(cx, receiver, [timeline, attrs.upcast()]);
            }
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, element, props, key, children)
    })
}
