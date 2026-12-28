pub mod profile;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Directory {
    pub search: bool,
    pub keep_type: bool,
    pub current: Vec<&'static str>,
    pub first: Option<Vec<&'static str>>,
    pub clear: Option<Vec<&'static str>>,
    pub next: Vec<&'static str>,
}

pub fn directory(search: bool, cursor: bool, filtered: bool) -> Directory {
    let fields = |with_search: bool, with_cursor: bool| {
        let mut keys = Vec::new();
        if with_search && search {
            keys.push("search");
        }
        if with_cursor {
            keys.push("cursor");
        }
        if filtered {
            keys.push("type");
        }
        keys
    };
    Directory {
        search,
        keep_type: filtered,
        current: fields(true, cursor),
        first: cursor.then(|| fields(true, false)),
        clear: search.then(|| fields(false, false)),
        next: fields(true, true),
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub truncate_at: Option<usize>,
    pub joined: bool,
    pub title: &'static str,
}

pub fn row(id_units: f64, signed_in: bool) -> Row {
    Row {
        truncate_at: (id_units > 14.0).then_some(14),
        joined: !signed_in,
        title: if signed_in {
            "Last sign-in"
        } else {
            "Has not signed in since lastSignInAt tracking was enabled — falling back to account creation time"
        },
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub bootstrap: bool,
    pub own: bool,
    pub admin: bool,
    pub verified_devices: usize,
    pub email_methods: usize,
    pub all_verified: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub access: &'static str,
    pub role_hint: &'static str,
    pub can_manage: bool,
    pub email_verified: Option<bool>,
    pub has_device: bool,
    pub totp_status_label: String,
}

pub fn detail(account: Account) -> Detail {
    let access = if account.bootstrap {
        "bootstrap"
    } else if account.admin {
        "role"
    } else {
        "none"
    };
    let role_hint = if account.bootstrap {
        "Granted via the environment bootstrap allowlist and cannot be changed from here."
    } else if account.own {
        "You cannot change your own access."
    } else if account.admin {
        "Can manage every user and organization in this panel."
    } else {
        "Standard account with no super-admin access."
    };
    Detail {
        access,
        role_hint,
        can_manage: !account.bootstrap && !account.own,
        email_verified: (account.email_methods > 0).then_some(account.all_verified),
        has_device: account.verified_devices > 0,
        totp_status_label: match account.verified_devices {
            0 => "No verified TOTP device".into(),
            1 => "TOTP active (1 device)".into(),
            n => format!("TOTP active ({n} devices)"),
        },
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Links {
    pub current: String,
    pub first: Option<String>,
    pub clear: Option<String>,
    pub next: Option<String>,
    pub tabs: std::collections::BTreeMap<&'static str, String>,
}

fn href(search: &str, cursor: &str, filter: &str) -> String {
    let mut query = String::new();
    for (key, value) in [("search", search), ("cursor", cursor)] {
        if !value.is_empty() {
            crate::append_query(&mut query, key, value);
        }
    }
    if filter != "all" {
        crate::append_query(&mut query, "type", filter);
    }
    format!("/users{query}")
}

pub fn links(search: &str, cursor: &str, filter: &str, next: &str) -> Links {
    let active = crate::users::parse_filter(filter);
    let tabs = ["all", "mobile", "business"]
        .into_iter()
        .map(|key| (key, href(search, "", key)))
        .collect();
    Links {
        current: href(search, cursor, active),
        first: (!cursor.is_empty()).then(|| href(search, "", active)),
        clear: (!search.is_empty()).then(|| href("", "", active)),
        next: (!next.is_empty()).then(|| href(search, next, active)),
        tabs,
    }
}

#[derive(Deserialize)]
pub struct FilterTab {
    pub key: String,
    pub label: String,
    pub hint: String,
    pub href: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListOptions {
    pub filter: String,
    pub keep_type: bool,
    pub tabs: Vec<FilterTab>,
    pub clear: Option<String>,
    pub first: Option<String>,
    pub next: Option<String>,
    pub count: usize,
}

pub(crate) type Attributes = Vec<(&'static str, Value)>;
type Draw<'a, T, E> = dyn FnMut(&'static str, Attributes, Vec<T>) -> Result<T, E> + 'a;

fn heading<T, E>(export: T, draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let title = draw(
        "h1",
        vec![
            (
                "className",
                json!("text-[26px] font-normal tracking-[-0.015em] text-[color:var(--ink)]"),
            ),
            ("style", json!({"fontFamily":"var(--font-serif-display)"})),
            ("children", json!("Users")),
        ],
        vec![],
    )?;
    let description = draw(
        "p",
        vec![
            (
                "className",
                json!("text-[13.5px] text-[color:var(--ink-muted)]"),
            ),
            (
                "children",
                json!("Manage everyone with access to your Yosemite Crew account."),
            ),
        ],
        vec![],
    )?;
    let copy = draw(
        "div",
        vec![("className", json!("flex flex-col gap-[3px]"))],
        vec![title, description],
    )?;
    draw(
        "header",
        vec![(
            "className",
            json!("flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between"),
        )],
        vec![copy, export],
    )
}

fn filter_tabs<T, E>(options: &ListOptions, draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let mut links = Vec::with_capacity(options.tabs.len());
    for tab in &options.tabs {
        let mut properties = vec![("key", json!(tab.key)), ("href", json!(tab.href))];
        let class = if tab.key == options.filter {
            properties.push(("aria-current", json!("page")));
            "inline-flex items-center gap-2 rounded-full border border-btn bg-btn px-3.5 py-1.5 text-sm font-medium text-btn-ink"
        } else {
            "inline-flex items-center gap-2 rounded-full border border-line bg-surface px-3.5 py-1.5 text-sm font-medium text-ink-2 transition-colors hover:bg-raised"
        };
        properties.extend([
            ("title", json!(tab.hint)),
            ("className", json!(class)),
            ("children", json!(tab.label)),
        ]);
        links.push(draw("Link", properties, vec![])?);
    }
    draw(
        "nav",
        vec![
            ("className", json!("flex flex-wrap gap-2")),
            ("aria-label", json!("Filter users by sign-in method")),
        ],
        links,
    )
}

fn search_form<T, E>(options: &ListOptions, search: T, draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let mut fields = Vec::new();
    if options.keep_type {
        fields.push(draw(
            "input",
            vec![
                ("type", json!("hidden")),
                ("name", json!("type")),
                ("value", json!(options.filter)),
            ],
            vec![],
        )?);
    }
    fields.push(search);
    let label = draw("span", vec![("children", json!("Search"))], vec![])?;
    fields.push(draw("button",vec![
        ("type",json!("submit")),
        ("className",json!("yc-primary-button inline-flex h-10 min-w-[6.5rem] items-center justify-center rounded-full bg-[var(--btn)] px-5 text-[13.5px] font-semibold text-[color:var(--btn-ink)]")),
    ],vec![label])?);
    if let Some(clear) = &options.clear {
        fields.push(draw("Link",vec![
            ("href",json!(clear)),
            ("className",json!("inline-flex h-10 min-w-[5.5rem] items-center justify-center rounded-full border border-[color:var(--divider)] px-5 text-[13px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)]")),
            ("children",json!("Clear")),
        ],vec![])?);
    }
    draw(
        "form",
        vec![
            ("action", json!("/users")),
            ("method", json!("get")),
            (
                "className",
                json!("flex w-full max-w-xl items-center gap-[10px]"),
            ),
        ],
        fields,
    )
}

fn pagination<T, E>(options: &ListOptions, draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let unit = if options.count == 1 { "user" } else { "users" };
    let count = draw(
        "span",
        vec![("children", json!(["Showing ", options.count, " ", unit]))],
        vec![],
    )?;
    let mut links = Vec::new();
    for (href, label, class) in [
        (
            &options.first,
            "← First page",
            "inline-flex h-8 items-center rounded-full border border-[color:var(--divider)] px-[14px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)]",
        ),
        (
            &options.next,
            "Next →",
            "inline-flex h-8 items-center rounded-full bg-[var(--btn)] px-[14px] font-semibold text-[color:var(--btn-ink)] transition-opacity hover:opacity-90",
        ),
    ] {
        if let Some(target) = href {
            links.push(draw(
                "Link",
                vec![
                    ("href", json!(target)),
                    ("className", json!(class)),
                    ("children", json!(label)),
                ],
                vec![],
            )?);
        }
    }
    let buttons = draw(
        "div",
        vec![("className", json!("flex items-center gap-[10px]"))],
        links,
    )?;
    draw(
        "nav",
        vec![
            (
                "className",
                json!(
                    "flex items-center justify-between text-[12.5px] text-[color:var(--ink-muted)]"
                ),
            ),
            ("aria-label", json!("Pagination")),
        ],
        vec![count, buttons],
    )
}

pub fn list_page<T, E>(
    options: ListOptions,
    export: T,
    search: T,
    contents: T,
    mut draw: impl FnMut(&'static str, Attributes, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let header = heading(export, &mut draw)?;
    let tabs = filter_tabs(&options, &mut draw)?;
    let form = search_form(&options, search, &mut draw)?;
    let body = if options.count == 0 {
        draw(
            "div",
            vec![(
                "className",
                json!(
                    "rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] p-10 text-center text-[13.5px] text-[color:var(--ink-muted)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]"
                ),
            )],
            vec![contents],
        )?
    } else {
        contents
    };
    let pager = pagination(&options, &mut draw)?;
    draw(
        "div",
        vec![("className", json!("flex flex-col gap-[22px]"))],
        vec![header, tabs, form, body, pager],
    )
}
