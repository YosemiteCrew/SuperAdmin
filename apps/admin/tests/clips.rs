use superadmin::clips::{self, Field::*, Fields};

fn object(fields: Fields<String>) -> Result<String, ()> {
    Ok(fields
        .into_iter()
        .map(|(key, value)| format!("{key}:{value}"))
        .collect::<Vec<_>>()
        .join(","))
}

#[test]
fn direct_post_keeps_each_option_and_both_size_reads() {
    let result = clips::upload_body(
        Some(["caption", "level", "comment", "duet", "stitch", "cover"].map(String::from)),
        ["10".into(), "11".into()],
        clips::SOURCE.into(),
        clips::CHUNKS.to_string(),
        object,
    )
    .unwrap();
    assert_eq!(
        result,
        concat!(
            "post_info:title:caption,privacy_level:level,disable_comment:comment,",
            "disable_duet:duet,disable_stitch:stitch,video_cover_timestamp_ms:cover,",
            "source_info:source:FILE_UPLOAD,video_size:10,chunk_size:11,total_chunk_count:1"
        )
    );
}

#[test]
fn draft_contains_only_a_single_file_chunk() {
    let result = clips::upload_body(
        None,
        ["0".into(), "0".into()],
        clips::SOURCE.into(),
        clips::CHUNKS.to_string(),
        object,
    )
    .unwrap();
    assert_eq!(
        result,
        "source_info:source:FILE_UPLOAD,video_size:0,chunk_size:0,total_chunk_count:1"
    );
}

#[test]
fn range_ends_at_the_last_byte() {
    for (size, expected) in [
        (0.0, "bytes 0--1/0"),
        (1.0, "bytes 0-0/1"),
        (67_108_864.0, "bytes 0-67108863/67108864"),
    ] {
        assert_eq!(
            clips::content_range(size, |v| Ok::<_, ()>(v.to_string())).unwrap(),
            expected
        );
    }
}

#[test]
fn creator_reads_options_before_name_and_filters_after_it() {
    let mut reads = vec![];
    let fields = clips::creator(|field| {
        reads.push(field);
        Ok::<_, ()>(reads.len())
    })
    .unwrap();
    assert_eq!(
        reads,
        [
            Options("privacy_level_options"),
            Text("creator_nickname"),
            Privacy(1),
            Seconds("max_video_post_duration_sec"),
            Flag("comment_disabled"),
            Flag("duet_disabled"),
            Flag("stitch_disabled")
        ]
    );
    assert_eq!(
        fields,
        [
            ("nickname", 2),
            ("privacyOptions", 3),
            ("maxVideoSeconds", 4),
            ("commentDisabled", 5),
            ("duetDisabled", 6),
            ("stitchDisabled", 7)
        ]
    );
}

#[test]
fn duration_preserves_only_finite_numbers() {
    for n in [
        None,
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(f64::NAN),
    ] {
        assert_eq!(clips::seconds(n), 0.0);
    }
    for n in [-0.0, -0.5, 35.25, f64::MAX] {
        assert_eq!(clips::seconds(Some(n)).to_bits(), n.to_bits());
    }
}

#[test]
fn upload_target_reads_only_the_two_strings() {
    let mut reads = vec![];
    let fields = clips::target(|field| {
        reads.push(field);
        Ok::<_, ()>(reads.len())
    })
    .unwrap();
    assert_eq!(reads, [Text("publish_id"), Text("upload_url")]);
    assert_eq!(fields, [("publishId", 1), ("uploadUrl", 2)]);
}

#[test]
fn status_reads_the_original_id_key_once_before_text() {
    let mut reads = vec![];
    let fields = clips::status(|field| {
        reads.push(field);
        Ok::<_, ()>(reads.len())
    })
    .unwrap();
    assert_eq!(
        reads,
        [
            Raw("publicaly_available_post_id"),
            Text("status"),
            Text("fail_reason"),
            PostIds(1)
        ]
    );
    assert_eq!(fields, [("status", 2), ("failReason", 3), ("postIds", 4)]);
}
