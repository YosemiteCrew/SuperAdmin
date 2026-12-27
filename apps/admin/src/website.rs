use crate::corroboration::Check;

fn prefix(input: &[u16], literal: &[u8]) -> bool {
    input.len() >= literal.len() && input.iter().zip(literal).all(|(&a, &b)| a == u16::from(b))
}

/// Scan lowercased HTML once. Keep the original code units even across tag boundaries.
pub fn visible_text(mut html: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(html.len() * 2);
    while let Some((&unit, rest)) = html.split_first() {
        if unit != u16::from(b'<') {
            out.extend_from_slice(&unit.to_le_bytes());
            html = rest;
            continue;
        }
        let end: &[u8] = if prefix(html, b"<script") {
            b"</script>"
        } else if prefix(html, b"<style") {
            b"</style>"
        } else {
            b">"
        };
        let Some(index) = rest.windows(end.len()).position(|w| prefix(w, end)) else {
            break;
        };
        html = &rest[index + end.len()..];
    }
    out
}

// Only ASCII letters and digits can participate in a match.
fn searchable(units: &[u16]) -> String {
    units
        .iter()
        .map(|&unit| match unit {
            48..=57 | 97..=122 => unit as u8 as char,
            _ => ' ',
        })
        .collect()
}

pub fn fallback(lower_name: &[u16], text: &[u16]) -> Check {
    let page = searchable(text);
    let mut total = 0;
    let mut hits = 0;
    for token in searchable(lower_name)
        .split_ascii_whitespace()
        .filter(|t| t.len() > 2)
    {
        total += 1;
        if page.contains(token) {
            hits += 1;
        }
    }
    let (status, detail) = if total > 0 && hits * 2 >= total {
        ("pass", "Live, and the page mentions the business name.")
    } else {
        (
            "warn",
            "Live, but the page does not clearly mention the business name.",
        )
    };
    Check {
        id: "website",
        label: "Website",
        status,
        detail,
    }
}
