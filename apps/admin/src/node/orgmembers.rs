use crate::orgmembers;
use neon::types::extract::Json;

#[neon::export]
fn organization_members(available: bool, length: f64, count: f64) -> Json<orgmembers::Members> {
    Json(orgmembers::members(available, length, count))
}

#[neon::export]
fn member_uses_code(is_null: bool, is_undefined: bool) -> bool {
    orgmembers::use_role_code(is_null, is_undefined)
}

#[neon::export]
fn member_join_date(invalid: bool) -> Json<orgmembers::JoinDate> {
    Json(orgmembers::join_date(invalid))
}

#[neon::export]
fn organization_avatar_dimension(size: f64, icon: bool) -> f64 {
    orgmembers::avatar_dimension(size, icon).into()
}
