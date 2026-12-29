pub type Fields<T> = Vec<(&'static str, T)>;

pub const SOURCE: &str = "FILE_UPLOAD";
pub const CHUNKS: u32 = 1;

pub fn upload_body<T, E>(
    options: Option<[T; 6]>,
    [size, chunk]: [T; 2],
    source: T,
    count: T,
    mut object: impl FnMut(Fields<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut body = Vec::new();
    if let Some([title, privacy, comment, duet, stitch, cover]) = options {
        let post = object(vec![
            ("title", title),
            ("privacy_level", privacy),
            ("disable_comment", comment),
            ("disable_duet", duet),
            ("disable_stitch", stitch),
            ("video_cover_timestamp_ms", cover),
        ])?;
        body.push(("post_info", post));
    }
    let source_info = object(vec![
        ("source", source),
        ("video_size", size),
        ("chunk_size", chunk),
        ("total_chunk_count", count),
    ])?;
    body.push(("source_info", source_info));
    object(body)
}

pub fn content_range<E>(
    size: f64,
    mut number: impl FnMut(f64) -> Result<String, E>,
) -> Result<String, E> {
    Ok(format!("bytes 0-{}/{}", number(size - 1.0)?, number(size)?))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Field<T> {
    Text(&'static str),
    Flag(&'static str),
    Seconds(&'static str),
    Options(&'static str),
    Privacy(T),
    Raw(&'static str),
    PostIds(T),
}

pub fn creator<T, E>(mut read: impl FnMut(Field<T>) -> Result<T, E>) -> Result<Fields<T>, E> {
    let options = read(Field::Options("privacy_level_options"))?;
    Ok(vec![
        ("nickname", read(Field::Text("creator_nickname"))?),
        ("privacyOptions", read(Field::Privacy(options))?),
        (
            "maxVideoSeconds",
            read(Field::Seconds("max_video_post_duration_sec"))?,
        ),
        ("commentDisabled", read(Field::Flag("comment_disabled"))?),
        ("duetDisabled", read(Field::Flag("duet_disabled"))?),
        ("stitchDisabled", read(Field::Flag("stitch_disabled"))?),
    ])
}

pub fn target<T, E>(mut read: impl FnMut(Field<T>) -> Result<T, E>) -> Result<Fields<T>, E> {
    Ok(vec![
        ("publishId", read(Field::Text("publish_id"))?),
        ("uploadUrl", read(Field::Text("upload_url"))?),
    ])
}

pub fn status<T, E>(mut read: impl FnMut(Field<T>) -> Result<T, E>) -> Result<Fields<T>, E> {
    let ids = read(Field::Raw("publicaly_available_post_id"))?;
    Ok(vec![
        ("status", read(Field::Text("status"))?),
        ("failReason", read(Field::Text("fail_reason"))?),
        ("postIds", read(Field::PostIds(ids))?),
    ])
}

pub fn seconds(value: Option<f64>) -> f64 {
    value.filter(|v| v.is_finite()).unwrap_or(0.0)
}
