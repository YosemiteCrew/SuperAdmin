pub const DEFAULT: usize = 0;

// The adapter looks up the exact JS value in API_ENVIRONMENTS.
pub fn environment<E>(
    repeated: bool,
    lookup: impl FnOnce(Option<usize>) -> Result<f64, E>,
) -> Result<usize, E> {
    let index = lookup(repeated.then_some(0))?;
    Ok(if index == 1.0 { 1 } else { DEFAULT })
}

pub fn parameter(index: f64) -> Option<&'static str> {
    (index != DEFAULT as f64).then_some("env")
}

#[derive(Debug, PartialEq)]
pub struct Request {
    pub method: &'static str,
    pub content_type: &'static str,
    pub use_default: bool,
    pub serialize: bool,
}

pub fn plan(verb: &str, has_base: bool, has_body: bool) -> Option<Request> {
    let (method, accepts_body) = match verb {
        "get" => ("GET", false),
        "post" => ("POST", true),
        "put" => ("PUT", true),
        "patch" => ("PATCH", true),
        "delete" => ("DELETE", false),
        _ => return None,
    };
    Some(Request {
        method,
        content_type: "application/json",
        use_default: !has_base,
        serialize: accepts_body && has_body,
    })
}

pub fn error_prefix(ok: bool) -> Option<&'static str> {
    (!ok).then_some("HTTP ")
}
