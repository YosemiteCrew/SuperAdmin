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

type Element<'a> = Handle<'a, JsValue>;

fn group<'a, const N: usize>(
    cx: &mut FunctionContext<'a>,
    fields: Handle<'a, JsObject>,
    name: &str,
) -> NeonResult<[Element<'a>; N]> {
    let source = fields.get::<JsArray, _, _>(cx, name)?;
    if source.len(cx) != N as u32 {
        return cx.throw_type_error("Unexpected organization field count");
    }
    let mut group = [cx.undefined().upcast(); N];
    for (index, value) in group.iter_mut().enumerate() {
        *value = source.get_value(cx, index as u32)?;
    }
    Ok(group)
}

fn profile_fields<'a>(
    cx: &mut FunctionContext<'a>,
    fields: Handle<'a, JsObject>,
) -> NeonResult<orgdetail::Profile<Element<'a>>> {
    let verification = fields.get_value(cx, "verification")?;
    let checks = if verification.is_a::<JsNull, _>(cx) {
        orgdetail::Checks::Pending(fields.get::<JsString, _, _>(cx, "checksHref")?.value(cx))
    } else {
        let result = verification.downcast_or_throw::<JsObject, _>(cx)?;
        orgdetail::Checks::Shown {
            flag: result.get_value(cx, "flag")?,
            panel: result.get_value(cx, "panel")?,
        }
    };
    Ok(orgdetail::Profile {
        activity_href: fields.get::<JsString, _, _>(cx, "activityHref")?.value(cx),
        avatar: fields.get_value(cx, "avatar")?,
        name: fields.get_value(cx, "name")?,
        badge_class: fields.get::<JsString, _, _>(cx, "badgeClass")?.value(cx),
        badge: fields.get_value(cx, "badge")?,
        id: fields.get_value(cx, "id")?,
        checks,
        actions: fields.get_value(cx, "actions")?,
        identity: group(cx, fields, "identity")?,
        contact: group(cx, fields, "contact")?,
        compliance: group(cx, fields, "compliance")?,
        activity: group(cx, fields, "activity")?,
        members: fields.get_value(cx, "members")?,
        notes: fields.get_value(cx, "notes")?,
    })
}

#[neon::export]
fn org_profile_page<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    use neon::types::extract::TryIntoJs;
    let create = cx.argument::<JsFunction>(0)?;
    let link = cx.argument::<JsValue>(1)?;
    let value = cx.argument::<JsValue>(2)?;
    let href = cx.argument::<JsString>(3)?.value(cx);
    let source = cx.argument::<JsValue>(4)?;
    let profile = if source.is_a::<JsNull, _>(cx) {
        None
    } else {
        let fields = source.downcast_or_throw::<JsObject, _>(cx)?;
        Some(profile_fields(cx, fields)?)
    };
    orgdetail::profile(&href, profile, &mut |tag, props, key, children| {
        let element = match tag {
            "Text" => return Json(props).try_into_js(cx),
            "Link" => link,
            "Value" => value,
            _ => cx.string(tag).upcast(),
        };
        super::views::render(cx, create, element, props, key, children)
    })
}
