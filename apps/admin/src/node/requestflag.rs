use crate::requestflag::{self, Flag};
use neon::types::extract::Json;

#[neon::export]
fn request_flag(labels: Json<Vec<String>>, groups: Json<Vec<Vec<usize>>>) -> Json<Option<Flag>> {
    Json(requestflag::plan(&labels.0, groups.0))
}
