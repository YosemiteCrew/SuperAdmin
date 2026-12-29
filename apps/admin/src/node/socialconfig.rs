use crate::socialconfig::{self, Network};
use neon::types::extract::Json;

#[neon::export]
fn social_config_ready(fields: Json<Option<[bool; 3]>>, key_present: bool) -> bool {
    socialconfig::ready(fields.0, key_present)
}

#[neon::export]
fn social_config_missing(
    network: Json<Network>,
    fields: Json<[bool; 3]>,
    key_usable: bool,
) -> Json<Vec<&'static str>> {
    Json(socialconfig::missing(network.0, fields.0, key_usable))
}
