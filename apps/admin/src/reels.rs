pub type Projection = [(&'static str, &'static str); 2];

pub const PROFILE: Projection = [("user_id", "userId"), ("username", "username")];
pub const UPLOAD_TARGET: Projection = [("id", "containerId"), ("uri", "uploadUri")];
pub const CONTAINER_STATUS: Projection = [("status_code", "statusCode"), ("status", "error")];

pub fn publishing_limit(usage: Option<f64>, total: Option<f64>) -> (f64, f64) {
    (
        usage.filter(|n| n.is_finite()).unwrap_or(0.0),
        total.filter(|n| n.is_finite()).unwrap_or(50.0),
    )
}

pub fn creation_fields<T>(
    video_url: Option<T>,
    caption: T,
    share_to_feed: T,
    mut literal: impl FnMut(&'static str) -> T,
) -> [(&'static str, T); 4] {
    [
        ("media_type", literal("REELS")),
        match video_url {
            Some(url) => ("video_url", url),
            None => ("upload_type", literal("resumable")),
        },
        ("caption", caption),
        ("share_to_feed", share_to_feed),
    ]
}
