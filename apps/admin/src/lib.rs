pub mod consent;
pub mod csv;
#[cfg(feature = "node")]
mod node;

pub fn trim(value: &str) -> &str {
    value.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
}
