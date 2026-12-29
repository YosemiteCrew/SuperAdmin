pub fn session_indices(present: &[bool]) -> Vec<usize> {
    present
        .iter()
        .enumerate()
        .filter_map(|(index, &available)| available.then_some(index))
        .collect()
}

pub fn device_label(verified: Option<usize>) -> String {
    match verified {
        None => "Status unavailable".into(),
        Some(0) => "No verified device".into(),
        Some(1) => "1 verified device".into(),
        Some(count) => format!("{count} verified devices"),
    }
}

pub fn admin_label(count: f64) -> &'static str {
    if count == 1.0 {
        "account holds"
    } else {
        "accounts hold"
    }
}

pub fn bootstrap_placeholder(count: f64) -> Option<&'static str> {
    if count > 0.0 {
        None
    } else {
        Some("None configured (set SUPERADMIN_BOOTSTRAP_EMAILS).")
    }
}

pub struct Settings<T> {
    pub email: T,
    pub profile: T,
    pub change_email: T,
    pub theme: T,
    pub device: T,
    pub sessions: T,
    pub system: Vec<(T, T)>,
    pub count: T,
    pub label: T,
    pub bootstrap: T,
    pub timeline: T,
}

type Property = (&'static str, &'static str);
pub enum Item<T> {
    Text(&'static str),
    Value(T),
    Element {
        tag: &'static str,
        props: Vec<Property>,
        key: Option<T>,
        children: Vec<Self>,
    },
}

use Item::{Element, Text, Value};

const CARD: &str = "rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] p-5 shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";
const STRIP: &str = "border-b border-[color:var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[11px] text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
const PANEL: &str = "overflow-hidden rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";
const TITLE: &str = "text-[15.5px] font-bold text-[color:var(--ink)]";
const ROW: &str = "flex items-center justify-between gap-[14px]";
const TERM: &str = "text-[13.5px] font-semibold text-[color:var(--ink)]";
const LABEL: &str = "text-[13px] font-semibold text-[color:var(--ink)]";
const SUB: &str = "text-[12px] text-[color:var(--ink-faint)]";
const ACTION: &str =
    "yc-auth-link-brand text-[12.5px] font-semibold text-[color:var(--blue-text)] hover:underline";
const COLUMN: &str = "flex flex-col gap-4";

fn tag<T>(tag: &'static str, props: Vec<Property>, children: Vec<Item<T>>) -> Item<T> {
    Element {
        tag,
        props,
        key: None,
        children,
    }
}
fn block<T>(name: &'static str, class: &'static str, children: Vec<Item<T>>) -> Item<T> {
    tag(name, vec![("className", class)], children)
}
fn label<T>(name: &'static str, class: &'static str, text: &'static str) -> Item<T> {
    block(name, class, vec![Text(text)])
}
fn link<T>(href: &'static str, class: &'static str, text: &'static str) -> Item<T> {
    tag(
        "Link",
        vec![("href", href), ("className", class)],
        vec![Text(text)],
    )
}
fn card<T>(id: &'static str, class: &'static str, children: Vec<Item<T>>) -> Item<T> {
    tag(
        "section",
        vec![("className", class), ("aria-labelledby", id)],
        children,
    )
}
fn heading<T>(id: &'static str, class: &'static str, text: &'static str) -> Item<T> {
    tag(
        "h2",
        vec![("id", id), ("className", class)],
        vec![Text(text)],
    )
}
fn header<T>() -> Item<T> {
    block(
        "header",
        "flex flex-col gap-[3px]",
        vec![
            label(
                "h1",
                "m-0 font-[family-name:var(--font-serif-display)] text-[28px] font-normal tracking-[-0.015em] text-[color:var(--ink)]",
                "Settings",
            ),
            label(
                "p",
                "text-[13.5px] text-[color:var(--ink-muted)]",
                "Manage your profile, security, and the panel.",
            ),
        ],
    )
}
fn profile<T>(email: T, form: T, change: T) -> Item<T> {
    let address = block(
        "span",
        "font-semibold text-[color:var(--ink-muted)]",
        vec![Value(email)],
    );
    let subtitle = block(
        "p",
        "mt-0.5 mb-4 text-[12.5px] text-[color:var(--ink-faint)]",
        vec![Text("Signed in as"), Text(" "), address],
    );
    let edit = block(
        "div",
        "mt-[14px] border-t border-[color:var(--hairline)] pt-[14px]",
        vec![
            label("h3", TERM, "Sign-in email"),
            label(
                "p",
                "mt-0.5 mb-4 text-[11.5px] text-[color:var(--ink-faint)]",
                "Change the email you sign in with. The new address must be verified.",
            ),
            Value(change),
        ],
    );
    card(
        "profile-heading",
        CARD,
        vec![
            heading("profile-heading", TITLE, "Profile"),
            subtitle,
            Value(form),
            edit,
        ],
    )
}
fn appearance<T>(toggle: T) -> Item<T> {
    let description = block(
        "div",
        "flex max-w-max flex-1 flex-col gap-0.5",
        vec![
            heading("appearance-heading", TITLE, "Appearance"),
            label(
                "p",
                "text-[12.5px] text-[color:var(--ink-faint)]",
                "Match the system setting, or force light or dark.",
            ),
        ],
    );
    card(
        "appearance-heading",
        CARD,
        vec![block(
            "div",
            "flex flex-wrap items-center justify-between gap-[14px]",
            vec![description, Value(toggle)],
        )],
    )
}
fn description<T>(title: Item<T>, details: Vec<Item<T>>) -> Item<T> {
    block(
        "div",
        "flex flex-col gap-px",
        vec![title, block("dd", SUB, details)],
    )
}
fn security<T>(device: T) -> Item<T> {
    let factors = description(
        label("dt", TERM, "Two-factor authentication"),
        vec![
            Value(device),
            Text(" · TOTP is required for all super admins."),
        ],
    );
    let manage = block(
        "div",
        ROW,
        vec![factors, link("/auth/mfa/totp", ACTION, "Manage device")],
    );
    let logout = description(
        label("dt", TERM, "Sign out everywhere"),
        vec![Text("End every session and return to sign-in.")],
    );
    let button = tag(
        "button",
        vec![
            ("type", "submit"),
            (
                "className",
                "h-[34px] rounded-full border border-[color:var(--danger-border)] px-[15px] text-[12.5px] font-semibold text-[color:var(--danger-text)] transition-colors hover:bg-[var(--danger-bg)]",
            ),
        ],
        vec![Text("Sign out everywhere")],
    );
    let row = block(
        "div",
        "flex items-center justify-between gap-[14px] border-t border-[color:var(--hairline)] pt-[13px]",
        vec![logout, tag("form", vec![], vec![button])],
    );
    card(
        "security-heading",
        CARD,
        vec![
            heading("security-heading", TITLE, "Security"),
            block(
                "dl",
                "mt-[13px] flex flex-col gap-[13px]",
                vec![manage, row],
            ),
        ],
    )
}
fn system<T: Clone>(rows: Vec<(T, T)>) -> Item<T> {
    let items = rows
        .into_iter()
        .map(|(name, value)| Element {
            tag: "div",
            props: vec![(
                "className",
                "flex items-center justify-between gap-[14px] px-[18px] py-[9px]",
            )],
            key: Some(name.clone()),
            children: vec![
                block(
                    "dt",
                    "text-[12.5px] text-[color:var(--ink-faint)]",
                    vec![Value(name)],
                ),
                block(
                    "dd",
                    "text-right text-[12.5px] font-semibold text-[color:var(--ink)]",
                    vec![Value(value)],
                ),
            ],
        })
        .collect();
    card(
        "system-heading",
        PANEL,
        vec![
            heading("system-heading", STRIP, "System"),
            block("dl", "flex flex-col py-1.5", items),
        ],
    )
}
fn access<T>(count: T, phrase: T, emails: T) -> Item<T> {
    let admins = description(
        label("dt", LABEL, "Super admins"),
        vec![
            Value(count),
            Text(" "),
            Value(phrase),
            Text(" "),
            Text("the superadmin role."),
        ],
    );
    let manage = block("div", ROW, vec![admins, link("/users", ACTION, "Manage")]);
    let bootstrap = block(
        "div",
        "border-t border-[color:var(--hairline)] pt-3",
        vec![
            label("dt", LABEL, "Bootstrap allowlist"),
            block(
                "dd",
                "mt-0.5 break-words text-[12px] text-[color:var(--ink-faint)]",
                vec![Value(emails)],
            ),
        ],
    );
    card(
        "access-heading",
        CARD,
        vec![
            heading("access-heading", TITLE, "Access"),
            block("dl", "mt-3 flex flex-col gap-3", vec![manage, bootstrap]),
        ],
    )
}
fn recent<T>(timeline: T) -> Item<T> {
    let title = label(
        "h2",
        "text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
        "Your recent activity",
    );
    let all = link(
        "/audit",
        "text-[12px] font-semibold text-[color:var(--blue-text)] hover:underline",
        "View all →",
    );
    let heading = block(
        "div",
        "flex items-center justify-between border-b border-[color:var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[11px]",
        vec![title, all],
    );
    block("section", PANEL, vec![heading, Value(timeline)])
}
pub fn page<T: Clone>(input: Settings<T>) -> Item<T> {
    let personal = block(
        "div",
        COLUMN,
        vec![
            profile(input.email, input.profile, input.change_email),
            appearance(input.theme),
            security(input.device),
            Value(input.sessions),
        ],
    );
    let panel = block(
        "div",
        COLUMN,
        vec![
            system(input.system),
            access(input.count, input.label, input.bootstrap),
            recent(input.timeline),
        ],
    );
    let grid = block(
        "div",
        "grid grid-cols-1 items-start gap-4 xl:grid-cols-[1.15fr_1fr]",
        vec![personal, panel],
    );
    block(
        "div",
        "flex w-full flex-col gap-[22px]",
        vec![header(), grid],
    )
}
