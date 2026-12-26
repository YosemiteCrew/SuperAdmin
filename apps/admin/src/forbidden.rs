use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum Props {
    Main {
        id: &'static str,
        tab_index: i32,
        class_name: &'static str,
        style: Value,
    },
    Other(Value),
}

pub fn forbidden_page<T, E>(
    mut element: impl FnMut(&'static str, Props, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let lock = element("Lock", Props::Other(json!({"size": 27})), vec![])?;
    let icon = element(
        "span",
        Props::Other(json!({
            "aria-hidden": "true",
            "className": "flex h-[62px] w-[62px] items-center justify-center rounded-[20px] border border-[color:var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]",
        })),
        vec![lock],
    )?;
    let title = element(
        "h1",
        Props::Other(json!({
            "className": "text-[34px] font-normal tracking-[-0.02em] text-[color:var(--ink)]",
            "style": { "fontFamily": "var(--font-serif-display)" },
            "children": "Access denied",
        })),
        vec![],
    )?;
    let description = element(
        "p",
        Props::Other(json!({
            "className": "max-w-md text-sm leading-[1.65] text-[color:var(--ink-muted)]",
            "children": "Your account doesn’t have Super Admin access. If you believe this is a mistake, contact a platform administrator.",
        })),
        vec![],
    )?;
    let button = element("SignOutButton", Props::Other(json!({})), vec![])?;
    element(
        "main",
        Props::Main {
            id: "main-content",
            tab_index: -1,
            class_name: "flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center",
            style: json!({
                "background": "radial-gradient(circle at 50% 30%, var(--auth-glow-1), transparent 50%), linear-gradient(180deg, var(--screen), var(--page))",
            }),
        },
        vec![icon, title, description, button],
    )
}
