use crate::socialcards::{self, Network};
use neon::types::extract::Json;

#[neon::export]
fn social_instructions(network: Json<Network>) -> Json<socialcards::Instructions> {
    Json(network.0.instructions())
}

#[neon::export]
fn social_disconnected(network: Json<Network>) -> &'static str {
    network.0.disconnected()
}

#[neon::export]
fn instagram_reel(named: bool, limited: bool) -> Json<socialcards::Reel> {
    Json(socialcards::reel(named, limited))
}

#[neon::export]
fn instagram_lapsed(named: bool) -> Json<socialcards::Lapsed> {
    Json(socialcards::lapsed(named))
}

#[neon::export]
fn tiktok_post(named: bool, creator: bool) -> Json<socialcards::Post> {
    Json(socialcards::post(named, creator))
}
