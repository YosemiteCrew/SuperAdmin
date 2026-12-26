use crate::users;
use neon::prelude::*;
use neon::types::extract::Json;

#[neon::export]
fn user_export_page(
    cx: &mut FunctionContext,
    completed: f64,
    has_cursor: bool,
) -> NeonResult<Json<Option<users::ExportPage>>> {
    match users::export_page(completed as usize, has_cursor) {
        Ok(page) => Ok(Json(page)),
        Err(message) => cx.throw_error(message),
    }
}

fn join<'a>(cx: &mut FunctionContext<'a>, values: Handle<'a, JsArray>) -> JsResult<'a, JsString> {
    let separator = cx.string("; ");
    values
        .get::<JsFunction, _, _>(cx, "join")?
        .call(cx, values, [separator.upcast()])?
        .downcast_or_throw(cx)
}

fn login_methods<'a>(
    cx: &mut FunctionContext<'a>,
    methods: Handle<'a, JsArray>,
) -> JsResult<'a, JsString> {
    let count = methods.len(cx);
    let recipes = JsArray::new(cx, count as usize);
    for i in 0..count {
        let method = methods.get::<JsObject, _, _>(cx, i)?;
        let recipe = method.get_value(cx, "recipeId")?;
        recipes.set(cx, i, recipe)?;
    }
    let unique = cx
        .global::<JsFunction>("Set")?
        .construct(cx, [recipes.upcast()])?;
    let array = cx.global::<JsFunction>("Array")?;
    let values = array
        .get::<JsFunction, _, _>(cx, "from")?
        .call(cx, array, [unique.upcast()])?
        .downcast_or_throw::<JsArray, _>(cx)?;
    join(cx, values)
}

#[neon::export]
fn user_export_row<'a>(cx: &mut FunctionContext<'a>) -> JsResult<'a, JsObject> {
    let user = cx.argument::<JsObject>(0)?;
    let emails = user.get::<JsArray, _, _>(cx, "emails")?;
    let mut email = emails.get_value(cx, 0)?;
    if email.is_a::<JsNull, _>(cx) || email.is_a::<JsUndefined, _>(cx) {
        email = cx.string("").upcast();
    }
    let logins = user.get::<JsArray, _, _>(cx, "loginMethods")?;
    let methods = login_methods(cx, logins)?;
    let ids = user.get::<JsArray, _, _>(cx, "tenantIds")?;
    let mut tenants = join(cx, ids)?;
    if tenants.size_utf16(cx) == 0 {
        tenants = cx.string(users::EXPORT_TENANT);
    }
    let timestamp = user.get_value(cx, "timeJoined")?;
    let date = cx
        .global::<JsFunction>("Date")?
        .construct(cx, [timestamp])?;
    let joined = super::iso(cx, date.upcast())?;
    let id = user.get_value(cx, "id")?;
    super::export_row(
        cx,
        vec![
            ("email", email),
            ("methods", methods.upcast()),
            ("tenants", tenants.upcast()),
            ("joined", joined),
            ("userId", id),
        ],
    )
}
