use super::{Attributes, Draw};
use serde::Deserialize;
use serde_json::json;

const PANEL: &str = "overflow-hidden rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";
const TITLE: &str = "border-b border-[color:var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[11px] text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
const BODY: &str =
    "flex flex-col gap-[14px] p-[18px] sm:flex-row sm:items-center sm:justify-between";
const STATE: &str = "text-[13.5px] font-semibold text-[color:var(--ink)]";
const FIELD: &str = "mt-[3px] text-[13.5px] font-medium text-[color:var(--ink)]";
const HINT: &str = "text-[12px] leading-[1.5] text-[color:var(--ink-faint)] text-pretty";

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    None,
    Bootstrap,
    Role,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub access: Access,
    pub disabled: bool,
    pub email_verified: Option<bool>,
    pub primary: bool,
}

pub struct Identity<T> {
    pub initials: T,
    pub email: T,
    pub id: T,
    pub export: T,
    pub emails: T,
    pub methods: T,
    pub tenants: T,
    pub joined: T,
    pub last_seen: Option<T>,
    pub phones: Option<T>,
}

pub struct Controls<T> {
    pub role_hint: T,
    pub role: T,
    pub status: T,
    pub verification: T,
    pub sessions: T,
    pub factors: T,
    pub reset: T,
    pub activity: T,
    pub delete: T,
}

fn block<T, E>(
    draw: &mut Draw<'_, T, E>,
    tag: &'static str,
    class: &str,
    children: Vec<T>,
) -> Result<T, E> {
    draw(tag, vec![("className", json!(class))], children)
}

fn label<T, E>(
    draw: &mut Draw<'_, T, E>,
    tag: &'static str,
    class: &str,
    text: &str,
) -> Result<T, E> {
    draw(
        tag,
        vec![("className", json!(class)), ("children", json!(text))],
        vec![],
    )
}

fn back<T, E>(draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let link = draw(
        "Link",
        vec![
            ("href", json!("/users")),
            (
                "className",
                json!(
                    "inline-flex items-center gap-[6px] text-[12.5px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:text-[color:var(--ink)]"
                ),
            ),
            ("children", json!("← Back to users")),
        ],
        vec![],
    )?;
    draw("div", vec![], vec![link])
}

fn header<T, E>(
    draw: &mut Draw<'_, T, E>,
    initials: T,
    email: T,
    id: T,
    export: T,
    disabled: bool,
) -> Result<T, E> {
    let avatar = draw(
        "span",
        vec![
            ("aria-hidden", json!("true")),
            (
                "className",
                json!(
                    "flex h-[46px] w-[46px] flex-none items-center justify-center rounded-full bg-[var(--avatar-violet-bg)] text-[15px] font-bold text-[color:var(--avatar-violet-ink)]"
                ),
            ),
        ],
        vec![initials],
    )?;
    let title = draw(
        "h1",
        vec![
            (
                "className",
                json!(
                    "truncate text-[27px] font-normal tracking-[-0.015em] text-[color:var(--ink)]"
                ),
            ),
            ("style", json!({"fontFamily":"var(--font-serif-display)"})),
        ],
        vec![email],
    )?;
    let mut names = vec![title];
    if disabled {
        names.push(label(draw,"span","flex-none rounded-full border border-[color:var(--warn-border)] bg-[var(--warn-bg)] px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] text-[color:var(--warn-text)]","Disabled")?);
    }
    let name = block(draw, "div", "flex items-baseline gap-3", names)?;
    let id = block(
        draw,
        "p",
        "font-mono text-[11.5px] text-[color:var(--ink-faint)]",
        vec![id],
    )?;
    let caption = block(
        draw,
        "div",
        "flex min-w-0 flex-col gap-[2px]",
        vec![name, id],
    )?;
    let person = block(
        draw,
        "div",
        "flex min-w-0 items-center gap-[14px]",
        vec![avatar, caption],
    )?;
    block(
        draw,
        "header",
        "flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between",
        vec![person, export],
    )
}

fn section<T, E>(draw: &mut Draw<'_, T, E>, title: &str, body: T) -> Result<T, E> {
    let heading = label(draw, "h2", TITLE, title)?;
    block(draw, "section", PANEL, vec![heading, body])
}

fn identity<T, E>(
    draw: &mut Draw<'_, T, E>,
    fields: Identity<T>,
    primary: bool,
    disabled: bool,
) -> Result<[T; 2], E> {
    let header = header(
        draw,
        fields.initials,
        fields.email,
        fields.id,
        fields.export,
        disabled,
    )?;
    let last_seen = match fields.last_seen {
        Some(time) => time,
        None => label(
            draw,
            "span",
            "font-normal text-[color:var(--ink-faint)]",
            "No sign-in recorded since tracking was enabled",
        )?,
    };
    let mut items = Vec::new();
    for (name, value) in [
        ("Emails", Some(fields.emails)),
        ("Login methods", Some(fields.methods)),
        ("Tenants", Some(fields.tenants)),
        ("First joined", Some(fields.joined)),
        ("Last seen", Some(last_seen)),
        ("Phone numbers", fields.phones),
    ] {
        if let Some(value) = value {
            let item = block(draw, "dd", FIELD, vec![value])?;
            items.push(definition(draw, name, item)?);
        }
    }
    let answer = label(draw, "dd", FIELD, if primary { "Yes" } else { "No" })?;
    items.push(definition(draw, "Primary user", answer)?);
    let list = block(
        draw,
        "dl",
        "grid grid-cols-1 gap-x-5 gap-y-[14px] p-[18px] sm:grid-cols-2",
        items,
    )?;
    Ok([header, section(draw, "Identity", list)?])
}

fn definition<T, E>(draw: &mut Draw<'_, T, E>, name: &str, item: T) -> Result<T, E> {
    let term = label(
        draw,
        "dt",
        "text-[10px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
        name,
    )?;
    draw("div", vec![], vec![term, item])
}

fn row<T, E>(draw: &mut Draw<'_, T, E>, state: T, hint: T, control: T) -> Result<T, E> {
    let description = block(draw, "div", "flex flex-col gap-[3px]", vec![state, hint])?;
    block(draw, "div", BODY, vec![description, control])
}

fn access_panel<T, E>(
    draw: &mut Draw<'_, T, E>,
    access: Access,
    hint: T,
    control: T,
) -> Result<T, E> {
    let badge = match access {
        Access::None => None,
        Access::Bootstrap => Some("Bootstrap"),
        Access::Role => Some("Role"),
    };
    let mut labels = vec![label(
        draw,
        "span",
        STATE,
        if badge.is_some() {
            "Super admin"
        } else {
            "Standard user"
        },
    )?];
    if let Some(text) = badge {
        labels.push(label(draw,"span","rounded-full bg-[var(--blue-soft)] px-[9px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] text-[color:var(--blue-text)]",text)?);
    }
    let state = block(draw, "div", "flex items-center gap-2", labels)?;
    let hint = block(draw, "p", HINT, vec![hint])?;
    let body = row(draw, state, hint, control)?;
    section(draw, "Access", body)
}

fn settings_panel<T, E>(
    draw: &mut Draw<'_, T, E>,
    title: &str,
    state: T,
    hint: &str,
    control: T,
) -> Result<T, E> {
    let hint = label(draw, "p", HINT, hint)?;
    let body = row(draw, state, hint, control)?;
    section(draw, title, body)
}

fn account_status<T, E>(draw: &mut Draw<'_, T, E>, disabled: bool, control: T) -> Result<T, E> {
    let (text, hint) = if disabled {
        (
            "Disabled",
            "This account is signed out everywhere and blocked from signing in until re-enabled.",
        )
    } else {
        (
            "Active",
            "Disabling blocks sign-in and revokes all sessions without deleting the account.",
        )
    };
    let state = label(draw, "p", STATE, text)?;
    settings_panel(draw, "Account status", state, hint, control)
}

fn danger_panel<T, E>(draw: &mut Draw<'_, T, E>, control: T) -> Result<T, E> {
    let title = label(
        draw,
        "h2",
        "text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--danger-text)]",
        "Danger zone",
    )?;
    let head = block(
        draw,
        "div",
        "border-b border-[color:var(--danger-border)] bg-[var(--danger-bg-faint)] px-[18px] py-[11px]",
        vec![title],
    )?;
    let state = label(draw, "p", STATE, "Delete this user")?;
    let hint = label(
        draw,
        "p",
        HINT,
        "Removes the account from SuperTokens core, revokes all sessions, and deletes their metadata. Cannot be undone.",
    )?;
    let body = row(draw, state, hint, control)?;
    block(
        draw,
        "section",
        "overflow-hidden rounded-[18px] border border-[color:var(--danger-border)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]",
        vec![head, body],
    )
}

pub fn page<T, E>(
    state: State,
    data: Identity<T>,
    controls: Controls<T>,
    mut draw: impl FnMut(&'static str, Attributes, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let mut children = vec![back(&mut draw)?];
    children.extend(identity(&mut draw, data, state.primary, state.disabled)?);
    children.push(access_panel(
        &mut draw,
        state.access,
        controls.role_hint,
        controls.role,
    )?);
    children.push(account_status(&mut draw, state.disabled, controls.status)?);
    if let Some(verified) = state.email_verified {
        let value = label(
            &mut draw,
            "p",
            STATE,
            if verified { "Verified" } else { "Not verified" },
        )?;
        children.push(settings_panel(&mut draw,"Email verification",value,"Whether this account's email address has been confirmed. You can override it manually here.",controls.verification)?);
    }
    children.push(controls.sessions);
    let factors = block(&mut draw, "p", STATE, vec![controls.factors])?;
    children.push(settings_panel(&mut draw,"Two-factor authentication",factors,"Resetting removes this user's authenticator device and signs them out everywhere, so they must enroll a new device at next sign-in. Use this when an admin loses access to their authenticator.",controls.reset)?);
    children.push(section(&mut draw, "Activity", controls.activity)?);
    children.push(danger_panel(&mut draw, controls.delete)?);
    block(&mut draw, "div", "flex flex-col gap-[22px]", children)
}
