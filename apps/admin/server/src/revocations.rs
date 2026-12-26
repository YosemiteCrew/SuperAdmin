use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

pub(crate) const PATH: &str = "/api/ap/revoked.json";

pub trait Revocations: Send + Sync + 'static {
    /// None means the complete ordered list was unavailable.
    fn revoked_ids(&self) -> impl Future<Output = Option<Vec<String>>> + Send;
}

pub(crate) async fn list(store: &impl Revocations) -> Response {
    match store.revoked_ids().await {
        Some(ids) => (
            [(
                header::CACHE_CONTROL,
                "public, max-age=86400, stale-while-revalidate=3600",
            )],
            Json(ids),
        )
            .into_response(),
        None => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response(),
    }
}
