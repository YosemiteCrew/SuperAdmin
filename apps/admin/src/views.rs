use serde_json::{Value, json};

pub fn missing_page<T, E>(
    standalone: bool,
    mut element: impl FnMut(&'static str, Value, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let title = element(
        "h1",
        json!({
            "className": "text-[34px] font-normal tracking-[-0.02em] text-[color:var(--ink)]",
            "style": { "fontFamily": "var(--font-serif-display)" },
            "children": "Page not found",
        }),
        vec![],
    )?;
    let description = element(
        "p",
        json!({
            "className": "max-w-md text-sm leading-[1.65] text-[color:var(--ink-muted)]",
            "children": "There is nothing at this address. It may have been removed, or the link may be mistyped.",
        }),
        vec![],
    )?;
    let link = element(
        "Link",
        json!({
            "href": "/dashboard",
            "className": "mt-1.5 inline-flex h-[42px] items-center rounded-full border border-[color:var(--divider)] px-[22px] text-[13.5px] font-semibold text-[color:var(--ink)] transition-colors hover:border-[color:var(--hairline-hover)] hover:bg-[var(--inset)]",
            "children": "Back to the dashboard",
        }),
        vec![],
    )?;
    let content = element(
        "div",
        json!({ "className": "flex min-h-[60vh] flex-col items-center justify-center gap-4 px-6 text-center" }),
        vec![title, description, link],
    )?;
    if standalone {
        element(
            "main",
            json!({ "id": "main-content", "tabIndex": -1 }),
            vec![content],
        )
    } else {
        Ok(content)
    }
}
