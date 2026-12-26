use serde::Serialize;

const TABS: [(&str, &str); 4] = [
    ("all", "All"),
    ("pending", "Pending"),
    ("verified", "Verified"),
    ("suspended", "Suspended"),
];

#[derive(Serialize)]
pub struct Tab {
    pub key: &'static str,
    pub label: &'static str,
    pub active: bool,
    pub suffix: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Navigation<'a> {
    pub active_filter: &'a str,
    pub environment: &'a str,
    pub demo: bool,
    pub keep_status: bool,
    pub keep_environment: bool,
    pub tabs: Vec<Tab>,
    pub row_suffix: String,
    pub environments: std::collections::BTreeMap<&'a str, String>,
}

fn append(out: &mut String, key: &str, value: &str) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    out.push(if out.is_empty() { '?' } else { '&' });
    out.push_str(key);
    out.push('=');
    for byte in value.bytes() {
        match byte {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => {
                out.push(byte as char)
            }
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 15) as usize] as char);
            }
        }
    }
}

pub fn navigation<'a>(
    status: &'a str,
    search: &str,
    demo: &str,
    env: &str,
    environments: &'a [String],
    default: &'a str,
) -> Navigation<'a> {
    let active_filter = crate::organizations::parse_filter(status);
    let environment = environments
        .iter()
        .find(|key| key.as_str() == env)
        .map_or(default, String::as_str);
    let demo = demo == "1";
    let suffix = |filter: &str, term: &str, backend: &str| {
        let mut out = String::new();
        if filter != "all" {
            append(&mut out, "status", filter);
        }
        if !term.is_empty() {
            append(&mut out, "search", term);
        }
        if demo {
            append(&mut out, "demo", "1");
        }
        if backend != default {
            append(&mut out, "env", backend);
        }
        out
    };
    Navigation {
        active_filter,
        environment,
        demo,
        keep_status: active_filter != "all",
        keep_environment: environment != default,
        tabs: TABS
            .into_iter()
            .map(|(key, label)| Tab {
                key,
                label,
                active: key == active_filter,
                suffix: suffix(key, search, environment),
            })
            .collect(),
        row_suffix: suffix("all", "", environment),
        environments: environments
            .iter()
            .map(|key| (key.as_str(), suffix(active_filter, search, key)))
            .collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub failed: bool,
    pub count_label: Option<&'static str>,
    pub banner: Option<&'static str>,
    pub empty_message: &'static str,
    pub no_match: Option<&'static str>,
}

pub fn view(failed: bool, total: f64, pending: f64, matches: f64) -> View {
    let populated = !failed && total != 0.0;
    View {
        failed,
        count_label: populated.then_some(if total == 1.0 {
            "business"
        } else {
            "businesses"
        }),
        banner: (populated && pending > 0.0).then_some(if pending == 1.0 {
            "business is"
        } else {
            "businesses are"
        }),
        empty_message: "No organizations yet.",
        no_match: (populated && matches == 0.0).then_some("No organizations match these filters."),
    }
}
