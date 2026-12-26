use serde_json::{Value, json};

pub fn last_admin(holders: f64) -> bool {
    holders <= 1.0
}

pub fn priority(is_self: bool, bootstrap: bool) -> u8 {
    match (is_self, bootstrap) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

pub enum Child<T> {
    Element(T),
    Text(&'static str),
}

pub fn page<T, E>(
    count: u32,
    mut element: impl FnMut(&'static str, Value, Vec<Child<T>>) -> Result<T, E>,
) -> Result<T, E> {
    use Child::{Element, Text};
    let title = element(
        "h1",
        json!({
            "className": "font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children": "Admins",
        }),
        vec![],
    )?;
    let description = element(
        "p",
        json!({
            "className": "text-[13.5px] text-[color:var(--ink-muted)]",
            "children": "All accounts with super-admin access to this panel. Bootstrap accounts carry a shield and are protected from revocation.",
        }),
        vec![],
    )?;
    let header = element(
        "header",
        json!({ "className": "flex flex-col gap-1" }),
        vec![Element(title), Element(description)],
    )?;
    let suffix = if count == 1 { "" } else { "s" };
    let summary = element(
        "span",
        json!({
            "className": "font-bold text-[color:var(--ink)]",
            "children": [count, " super admin", suffix, "."],
        }),
        vec![],
    )?;
    let icon = element(
        "IoPersonAddOutline",
        json!({ "aria-hidden": true, "className": "text-[13px]" }),
        vec![],
    )?;
    let label = element("span", json!({ "children": "Invite admin" }), vec![])?;
    let link = element(
        "Link",
        json!({
            "href": "/invites",
            "className": "yc-primary-button ml-auto inline-flex h-[31px] items-center gap-1.5 rounded-full bg-[var(--btn)] px-[14px] text-[12px] font-semibold text-[color:var(--btn-ink)]",
        }),
        vec![Element(icon), Element(label)],
    )?;
    let banner = element(
        "div",
        json!({ "className": "flex flex-wrap items-center gap-x-[6px] gap-y-2 rounded-[14px] border border-[var(--hairline)] bg-[var(--inset)] px-4 py-[11px] text-[13px] text-[color:var(--ink-muted)]" }),
        vec![
            Element(summary),
            Text("New admins join via an invite link or the bootstrap email list."),
            Element(link),
        ],
    )?;
    let table = element("AdminsTable", json!({}), vec![])?;
    element(
        "div",
        json!({ "className": "flex flex-col gap-[22px]" }),
        vec![Element(header), Element(banner), Element(table)],
    )
}
