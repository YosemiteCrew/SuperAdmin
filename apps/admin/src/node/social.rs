use crate::social;
use neon::prelude::*;
use neon::types::extract::{Json, TryIntoJs};
use serde_json::Value as Data;

#[neon::export]
fn is_privacy_level(cx: &mut FunctionContext) -> NeonResult<bool> {
    let value = cx.argument::<JsValue>(0)?;
    Ok(super::string(cx, value).is_some_and(|s| social::known_privacy(&s)))
}

fn field<'a>(cx: &mut FunctionContext<'a>, name: &str) -> JsResult<'a, JsValue> {
    let form = cx.argument::<JsObject>(0)?;
    let get = form.get::<JsFunction, _, _>(cx, "get")?;
    let key = cx.string(name);
    get.call(cx, form, [key.upcast()])
}

fn option(cx: &mut FunctionContext, key: &str) -> NeonResult<String> {
    let value = field(cx, key)?;
    Ok(super::string(cx, value).unwrap_or_default())
}

fn caption(cx: &mut FunctionContext, key: &str) -> NeonResult<String> {
    let value = field(cx, key)?;
    if value.is_a::<JsNull, _>(cx) || value.is_a::<JsUndefined, _>(cx) {
        return Ok(String::new());
    }
    Ok(value.to_string(cx)?.value(cx))
}

fn video_error(cx: &mut FunctionContext, value: Handle<JsValue>) -> NeonResult<Option<Data>> {
    let mut file = None;
    if let Ok(object) = value.downcast::<JsObject, _>(cx)
        && !value.is_a::<JsFunction, _>(cx)
        && let Ok(size) = object.get_value(cx, "size")?.downcast::<JsNumber, _>(cx)
        && let Ok(mime) = object.get_value(cx, "type")?.downcast::<JsString, _>(cx)
        && object
            .get_value(cx, "arrayBuffer")?
            .is_a::<JsFunction, _>(cx)
    {
        file = Some((size.value(cx), mime.value(cx)));
    }
    Ok(social::video_failure(
        file.as_ref().map(|(size, mime)| (*size, mime.as_str())),
    ))
}

#[neon::export]
fn check_video<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let video = cx.argument::<JsValue>(0)?;
    match video_error(cx, video)? {
        Some(error) => Json(error).try_into_js(cx),
        None => Ok(video),
    }
}

fn with_video<'a>(
    cx: &mut FunctionContext<'a>,
    data: Data,
    video: Handle<'a, JsValue>,
) -> JsResult<'a, JsValue> {
    let result = Json(data)
        .try_into_js(cx)?
        .downcast_or_throw::<JsObject, _>(cx)?;
    result.set(cx, "video", video)?;
    Ok(result.upcast())
}

#[neon::export]
fn parse_post_form<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let video = field(cx, "video")?;
    if let Some(error) = video_error(cx, video)? {
        return Json(error).try_into_js(cx);
    }
    let parsed = social::post(
        &option(cx, "mode")?,
        &caption(cx, "title")?,
        &option(cx, "privacy")?,
        [
            &option(cx, "disableComment")?,
            &option(cx, "disableDuet")?,
            &option(cx, "disableStitch")?,
        ],
    );
    match parsed {
        Err(error) => Json(error).try_into_js(cx),
        Ok(body) => with_video(cx, body, video),
    }
}

fn web_url(cx: &mut FunctionContext, raw: &str) -> Option<(String, String)> {
    cx.try_catch(|cx| {
        let url = cx.global::<JsFunction>("URL")?;
        let text = cx.string(raw);
        let parsed = url.construct(cx, [text.upcast()])?;
        let scheme = parsed.get::<JsString, _, _>(cx, "protocol")?.value(cx);
        let address = parsed.to_string(cx)?.value(cx);
        Ok((scheme, address))
    })
    .ok()
}

#[neon::export]
fn parse_reel_form<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsValue> {
    let parsed = social::reel(
        &caption(cx, "caption")?,
        &option(cx, "shareToFeed")?,
        &option(cx, "videoUrl")?,
        |url| web_url(cx, url),
    );
    let body = match parsed {
        Err(error) => return Json(error).try_into_js(cx),
        Ok(body) if body.get("videoUrl").is_some() => return Json(body).try_into_js(cx),
        Ok(body) => body,
    };
    let video = field(cx, "video")?;
    match video_error(cx, video)? {
        Some(error) => Json(error).try_into_js(cx),
        None => with_video(cx, body, video),
    }
}
