use crate::userpages;
use neon::types::extract::Json;

#[neon::export]
fn user_directory(search: bool, cursor: bool, filtered: bool) -> Json<userpages::Directory> {
    Json(userpages::directory(search, cursor, filtered))
}

#[neon::export]
fn user_row_display(id_units: f64, signed_in: bool) -> Json<userpages::Row> {
    Json(userpages::row(id_units, signed_in))
}

#[neon::export]
fn user_detail_display(account: Json<userpages::Account>) -> Json<userpages::Detail> {
    Json(userpages::detail(account.0))
}
