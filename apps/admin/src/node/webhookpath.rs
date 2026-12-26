use crate::webhookpath;
use neon::types::extract::Json;

#[neon::export]
fn webhook_allowed(destination: Json<serde_json::Value>) -> bool {
    webhookpath::allowed(destination.0)
}
