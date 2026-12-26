use crate::trim;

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
