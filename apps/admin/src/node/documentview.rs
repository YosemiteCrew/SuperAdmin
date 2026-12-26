use crate::documentview;
use neon::types::extract::Json;

#[neon::export]
fn document_view() -> Json<documentview::DocumentView> {
    Json(documentview::document_view())
}

#[neon::export]
fn skip_link() -> Json<documentview::SkipLink> {
    Json(documentview::skip_link())
}
