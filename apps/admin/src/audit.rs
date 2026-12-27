use crate::trim;
use serde_json::{Value, json};

pub struct Filter {
    action: Option<String>,
    pub search: String,
    from: Option<f64>,
    to: Option<f64>,
}

impl Filter {
    pub fn new(action: Option<String>, search: &str, from: Option<f64>, to: Option<f64>) -> Self {
        Self {
            action: action.filter(|a| a != "all"),
            search: trim(search).to_lowercase(),
            from,
            to,
        }
    }

    pub fn includes(&self, action: &str, at: f64) -> bool {
        !(self.action.as_deref().is_some_and(|a| a != action)
            || self.from.is_some_and(|from| at < from)
            || self.to.is_some_and(|to| at > to))
    }

    pub fn matches_text(&self, actor: &str, label: &str, target: &str) -> bool {
        format!("{actor} {label} {target}")
            .to_lowercase()
            .contains(&self.search)
    }
}

pub fn search_literal(value: &str) -> String {
    let mut result = String::new();
    for ch in trim(value).chars() {
        if matches!(ch, '\\' | '%' | '_') {
            result.push('\\');
        }
        result.push(ch);
    }
    result
}

pub struct DatabaseFilter {
    pub action: Option<String>,
    pub bounds: Vec<(&'static str, f64)>,
    pub alternatives: Option<Value>,
}

pub fn database_filter(
    action: Option<String>,
    search: &str,
    from: Option<f64>,
    to: Option<f64>,
) -> DatabaseFilter {
    let bounds = [("gte", from), ("lte", to)]
        .into_iter()
        .filter_map(|(name, time)| time.map(|value| (name, value)))
        .collect();
    let search = search_literal(search);
    let alternatives = (!search.is_empty()).then(|| {
        let literal = json!({ "contains": search, "mode": "insensitive" });
        json!([{ "actorEmail": literal }, { "targetLabel": literal }, { "targetId": literal }])
    });
    DatabaseFilter {
        action: action.filter(|value| !value.is_empty() && value != "all"),
        bounds,
        alternatives,
    }
}

pub fn day_bound(milliseconds: f64, end: bool) -> Option<f64> {
    if milliseconds.is_nan() {
        return None;
    }
    Some(if end {
        milliseconds + 86_400_000.0 - 1.0
    } else {
        milliseconds
    })
}

pub fn requested_page(value: f64) -> f64 {
    if value > 0.0 && value.fract() == 0.0 {
        value
    } else {
        1.0
    }
}

fn append_value(output: &mut String, value: &str) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                output.push(char::from(byte));
            }
            b' ' => output.push('+'),
            _ => {
                output.push('%');
                output.push(char::from(HEX[usize::from(byte >> 4)]));
                output.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }
}

pub fn href(action: &str, search: &str, from: &str, to: &str, page: f64, number: &str) -> String {
    let mut href = String::from("/audit");
    let mut separator = '?';
    for (name, value, include) in [
        ("action", action, action != "all"),
        ("q", search, !search.is_empty()),
        ("from", from, !from.is_empty()),
        ("to", to, !to.is_empty()),
        ("page", number, page > 1.0),
    ] {
        if include {
            href.push(separator);
            separator = '&';
            href.push_str(name);
            href.push('=');
            append_value(&mut href, value);
        }
    }
    href
}

pub struct Page {
    pub number: f64,
    pub pages: f64,
    pub start: f64,
    pub end: f64,
}

pub fn page(total: f64, requested: f64, size: f64) -> Page {
    let count = (total / size).ceil();
    let pages = if count.is_nan() {
        count
    } else {
        count.max(1.0)
    };
    let number = if pages.is_nan() {
        pages
    } else {
        requested.clamp(1.0, pages)
    };
    let start = (number - 1.0) * size;
    Page {
        number,
        pages,
        start,
        end: start + size,
    }
}

pub mod labels;
pub mod read;
