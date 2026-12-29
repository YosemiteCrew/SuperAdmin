use crate::accountreport;
use neon::types::extract::Json;

#[neon::export]
fn account_report(present: bool) -> Json<Option<accountreport::Report>> {
    Json(accountreport::report(present))
}

#[neon::export]
fn first_login_methods(labels: Json<Vec<u32>>) -> Json<Vec<usize>> {
    Json(accountreport::first_methods(&labels.0))
}

#[neon::export]
fn unreadable_export_section() -> Json<accountreport::SectionFailure> {
    Json(accountreport::unreadable())
}
