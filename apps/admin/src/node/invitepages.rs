use crate::invitepages;
use neon::types::extract::Json;

#[neon::export]
fn invite_presentation(status: Json<invitepages::Status>) -> Json<invitepages::Presentation> {
    Json(invitepages::presentation(status.0))
}
