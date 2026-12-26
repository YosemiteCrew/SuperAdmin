use crate::trim;
use serde_json::{Value, json};

const CAPTION_LIMIT: usize = 2200;
const VIDEO_BYTES: f64 = 67_108_864.0;

fn invalid(message: &str) -> Value {
    json!({"message":message, "status":400})
}

pub fn video_failure(file: Option<(f64, &str)>) -> Option<Value> {
    let Some((size, mime)) = file else {
        return Some(invalid("A video file is required"));
    };
    if size == 0.0 {
        return Some(invalid("The video file is empty"));
    }
    if size > VIDEO_BYTES {
        return Some(json!({"message":"The video exceeds the 64MB limit", "status":413}));
    }
    if !matches!(mime, "" | "video/mp4") {
        return Some(invalid("Only MP4 video is accepted"));
    }
    None
}

pub fn known_privacy(value: &str) -> bool {
    matches!(
        value,
        "PUBLIC_TO_EVERYONE" | "MUTUAL_FOLLOW_FRIENDS" | "FOLLOWER_OF_CREATOR" | "SELF_ONLY"
    )
}

fn caption(input: &str) -> Result<&str, Value> {
    let value = trim(input);
    if value.encode_utf16().count() > CAPTION_LIMIT {
        return Err(invalid("The caption exceeds 2200 characters"));
    }
    Ok(value)
}

pub fn post(mode: &str, title: &str, privacy: &str, disabled: [&str; 3]) -> Result<Value, Value> {
    let direct = mode == "direct";
    let title = caption(title)?;
    if direct && title.is_empty() {
        return Err(invalid("A caption is required"));
    }
    let privacy = if known_privacy(privacy) {
        privacy
    } else if direct {
        return Err(invalid("A valid privacy level is required"));
    } else {
        "SELF_ONLY"
    };
    let [comment, duet, stitch] = disabled.map(|v| v == "true");
    Ok(json!({
        "mode": if direct { "direct" } else { "draft" },
        "options": {
            "title": title, "privacy": privacy, "disableComment":comment,
            "disableDuet":duet, "disableStitch":stitch, "coverMs":1000
        }
    }))
}

pub fn reel(
    input: &str,
    share: &str,
    url: &str,
    parse_url: impl FnOnce(&str) -> Option<(String, String)>,
) -> Result<Value, Value> {
    let caption = caption(input)?;
    let mut result = json!({"options":{"caption":caption, "shareToFeed":share != "false"}});
    let raw = trim(url);
    if !raw.is_empty() {
        let (scheme, address) =
            parse_url(raw).ok_or_else(|| invalid("videoUrl must be a valid URL"))?;
        if scheme != "https:" {
            return Err(invalid("videoUrl must be an https URL"));
        }
        result["videoUrl"] = Value::String(address);
    }
    Ok(result)
}
