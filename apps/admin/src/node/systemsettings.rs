use crate::systemsettings;
use neon::types::extract::Json;

#[neon::export]
fn valid_email_shape(shape: String) -> bool {
    systemsettings::valid_email(&shape)
}

#[neon::export]
fn system_info_rows(
    has_env: bool,
    has_build: bool,
    configured: bool,
) -> Json<[systemsettings::Row; 5]> {
    Json(systemsettings::system_rows(has_env, has_build, configured))
}
