use crate::orgindicators;
use neon::types::extract::Json;

#[neon::export]
fn organization_checks_panel() -> Json<orgindicators::Panel> {
    Json(orgindicators::panel())
}

#[neon::export]
fn organization_check_badge(corroborated: bool) -> Json<orgindicators::Badge> {
    Json(orgindicators::badge(corroborated))
}

#[neon::export]
fn organization_backend_tab(
    configured: bool,
    selected: bool,
    production: bool,
) -> Json<orgindicators::Tab> {
    Json(orgindicators::tab(configured, selected, production))
}
