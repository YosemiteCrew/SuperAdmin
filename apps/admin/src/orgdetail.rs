use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub demo: bool,
    pub corroborate: bool,
    pub environment_query: String,
    pub checks_query: String,
    pub activity_limit: usize,
}

pub fn plan(demo: &str, checks: &str, environment: &str) -> Plan {
    let demo = demo == "1";
    let mut checks_query = String::from("?checks=1");
    if demo {
        checks_query.push_str("&demo=1");
    }
    let mut environment_query = String::new();
    if !environment.is_empty() {
        environment_query = format!("?env={environment}");
        checks_query.push_str("&env=");
        checks_query.push_str(environment);
    }
    Plan {
        demo,
        corroborate: checks == "1",
        environment_query,
        checks_query,
        activity_limit: 50,
    }
}

/// Each pair holds the assignment key and the lookup key in evaluation order.
pub fn top_actions(entries: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut counts = HashMap::new();
    let mut order = Vec::new();
    for &(key, lookup) in entries {
        let count = counts.get(&lookup).copied().unwrap_or(0) + 1;
        if counts.insert(key, count).is_none() {
            order.push(key);
        }
    }
    order.sort_by_key(|key| std::cmp::Reverse(counts[key]));
    order
        .into_iter()
        .take(4)
        .map(|key| (key, counts[&key]))
        .collect()
}

pub struct Frequency<T> {
    pub key: T,
    pub label: T,
    pub count: T,
}

pub struct Activity<T> {
    pub href: String,
    pub name: Option<T>,
    pub heading: Option<T>,
    pub limit: T,
    pub actions: Vec<Frequency<T>>,
}

type Paint<'a, T, E> = dyn FnMut(&'static str, Value, Option<T>, Vec<T>) -> Result<T, E> + 'a;

const BACK_LINK: &str = "inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:text-[color:var(--ink)]";
const CARD_HEAD: &str = "border-b border-[var(--hairline)] bg-[var(--screen-2)] px-[18px] py-[10px] text-[10.5px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]";
const CARD: &str = "overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]";

fn activity_header<T, E>(
    href: &str,
    name: Option<T>,
    heading: Option<T>,
    limit: T,
    draw: &mut Paint<'_, T, E>,
) -> Result<[T; 2], E> {
    let prefix = draw("Text", json!("← Back to "), None, vec![])?;
    let name = match name {
        Some(name) => name,
        None => draw("Text", json!("organization"), None, vec![])?,
    };
    let link = draw(
        "Link",
        json!({
            "href":href,
            "className":BACK_LINK
        }),
        None,
        vec![prefix, name],
    )?;
    let back = draw(
        "div",
        json!({"className":"flex flex-col gap-1"}),
        None,
        vec![link],
    )?;
    let text = match heading {
        Some(title) => title,
        None => draw("Text", json!("Organization activity"), None, vec![])?,
    };
    let title = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]"
        }),
        None,
        vec![text],
    )?;
    let start = draw(
        "Text",
        json!("Admin actions targeting this organization (last "),
        None,
        vec![],
    )?;
    let end = draw("Text", json!(" events)."), None, vec![])?;
    let subtitle = draw(
        "p",
        json!({"className":"text-[13.5px] text-[color:var(--ink-muted)]"}),
        None,
        vec![start, limit, end],
    )?;
    let header = draw(
        "header",
        json!({"className":"flex flex-col gap-[3px]"}),
        None,
        vec![title, subtitle],
    )?;
    Ok([back, header])
}

fn frequency<T, E>(action: Frequency<T>, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let number = draw(
        "p",
        json!({
            "className":"text-[32px] font-bold leading-none tracking-[-0.02em] text-[color:var(--ink)] tabular-nums"
        }),
        None,
        vec![action.count],
    )?;
    let pill = draw(
        "span",
        json!({
            "className":"inline-flex w-fit items-center rounded-full border border-[var(--hairline)] bg-[var(--inset)] px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] text-[color:var(--ink-muted)]"
        }),
        None,
        vec![action.label],
    )?;
    draw(
        "div",
        json!({"className":format!("flex flex-col gap-2 p-[18px] {CARD}")}),
        Some(action.key),
        vec![number, pill],
    )
}

fn event_history<T, E>(draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let title = draw(
        "h2",
        json!({
            "className":CARD_HEAD,
            "children":"Event history"
        }),
        None,
        vec![],
    )?;
    let timeline = draw(
        "Timeline",
        json!({
            "showTarget":false,
            "emptyMessage":"No admin actions have been recorded for this organization yet."
        }),
        None,
        vec![],
    )?;
    draw(
        "section",
        json!({"className":CARD}),
        None,
        vec![title, timeline],
    )
}

fn activity_footer<T, E>(limit: T, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let start = draw("Text", json!("Showing the most recent "), None, vec![])?;
    let more = draw(
        "Text",
        json!(" events. Full history is in the"),
        None,
        vec![],
    )?;
    let space = draw("Text", json!(" "), None, vec![])?;
    let link = draw(
        "Link",
        json!({
            "href":"/audit",
            "className":"underline transition-colors hover:text-[color:var(--ink)]",
            "children":"audit log"
        }),
        None,
        vec![],
    )?;
    let dot = draw("Text", json!("."), None, vec![])?;
    draw(
        "p",
        json!({"className":"text-[12px] text-[color:var(--ink-faint)]"}),
        None,
        vec![start, limit, more, space, link, dot],
    )
}

pub fn activity<T: Clone, E>(page: Activity<T>, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let mut children = Vec::from(activity_header(
        &page.href,
        page.name,
        page.heading,
        page.limit.clone(),
        draw,
    )?);
    if !page.actions.is_empty() {
        let cards = page
            .actions
            .into_iter()
            .map(|action| frequency(action, draw))
            .collect::<Result<_, _>>()?;
        children.push(draw(
            "section",
            json!({"className":"grid grid-cols-2 gap-3 sm:grid-cols-4"}),
            None,
            cards,
        )?);
    }
    children.push(event_history(draw)?);
    children.push(activity_footer(page.limit, draw)?);
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        None,
        children,
    )
}

pub struct Profile<T> {
    pub activity_href: String,
    pub avatar: T,
    pub name: T,
    pub badge_class: String,
    pub badge: T,
    pub id: T,
    pub checks: Checks<T>,
    pub actions: T,
    pub identity: [T; 4],
    pub contact: [T; 3],
    pub compliance: [T; 3],
    pub activity: [T; 4],
    pub members: T,
    pub notes: T,
}

pub enum Checks<T> {
    Pending(String),
    Shown { flag: T, panel: T },
}

fn unavailable<T, E>(draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let start = draw(
        "Text",
        json!("Couldn't load this organization. It will be available once the"),
        None,
        vec![],
    )?;
    let space = draw("Text", json!(" "), None, vec![])?;
    let route = draw(
        "span",
        json!({"className":"font-mono","children":"/v1/super-admin/businesses/:id"}),
        None,
        vec![],
    )?;
    let end = draw("Text", json!(" endpoint is connected."), None, vec![])?;
    draw(
        "div",
        json!({"className":"rounded-[18px] border border-dashed border-[var(--divider)] bg-[var(--screen)] p-10 text-center text-[13.5px] text-[color:var(--ink-muted)]"}),
        None,
        vec![start, space, route, end],
    )
}

fn section<T, E>(heading: &str, body: T, draw: &mut Paint<'_, T, E>) -> Result<T, E> {
    let title = draw(
        "h2",
        json!({"className":CARD_HEAD,"children":heading}),
        None,
        vec![],
    )?;
    draw(
        "section",
        json!({"className":CARD}),
        None,
        vec![title, body],
    )
}

fn details<T, E, const N: usize>(
    heading: &str,
    labels: [&str; N],
    values: [T; N],
    wide: Option<usize>,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let mut fields = Vec::with_capacity(N);
    for (index, (label, value)) in labels.into_iter().zip(values).enumerate() {
        let term = draw(
            "dt",
            json!({
                "className":"text-[10px] font-bold uppercase tracking-[0.1em] text-[color:var(--ink-faint)]",
                "children":label
            }),
            None,
            vec![],
        )?;
        let text = draw("Value", json!({}), None, vec![value])?;
        let description = draw(
            "dd",
            json!({"className":"text-[13px] font-medium text-[color:var(--ink)]"}),
            None,
            vec![text],
        )?;
        let field = draw(
            "div",
            json!({"className":"flex flex-col gap-0.5"}),
            None,
            vec![term, description],
        )?;
        fields.push(if Some(index) == wide {
            draw(
                "div",
                json!({"className":"sm:col-span-2"}),
                None,
                vec![field],
            )?
        } else {
            field
        });
    }
    let body = draw(
        "dl",
        json!({"className":"grid grid-cols-1 gap-x-5 gap-y-[11px] p-[18px] sm:grid-cols-2"}),
        None,
        fields,
    )?;
    section(heading, body, draw)
}

fn profile_title<T, E>(
    avatar: T,
    name: T,
    class: &str,
    badge: T,
    id: T,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let title = draw(
        "h1",
        json!({
            "className":"text-[27px] tracking-[-0.015em] text-[color:var(--ink)]",
            "style":{"fontFamily":"var(--font-serif-display)","fontWeight":400}
        }),
        None,
        vec![name],
    )?;
    let status = draw(
        "span",
        json!({"className":format!("inline-flex rounded-full px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em] {class}")}),
        None,
        vec![badge],
    )?;
    let line = draw(
        "div",
        json!({"className":"flex items-baseline gap-3"}),
        None,
        vec![title, status],
    )?;
    let number = draw(
        "p",
        json!({"className":"font-mono text-[11.5px] text-[color:var(--ink-faint)]"}),
        None,
        vec![id],
    )?;
    let caption = draw(
        "div",
        json!({"className":"flex flex-col gap-0.5"}),
        None,
        vec![line, number],
    )?;
    draw(
        "div",
        json!({"className":"flex items-center gap-3.5"}),
        None,
        vec![avatar, caption],
    )
}

fn profile_header<T, E>(
    title: T,
    checks: Checks<T>,
    actions: T,
    draw: &mut Paint<'_, T, E>,
) -> Result<Vec<T>, E> {
    let (control, panel) = match checks {
        Checks::Pending(href) => (
            draw(
                "Link",
                json!({
                    "href":href,
                    "className":"inline-flex h-[34px] items-center gap-1.5 rounded-full border border-[var(--hairline)] bg-[var(--screen)] px-[14px] text-xs font-semibold text-[color:var(--ink-muted)] transition-colors hover:bg-[var(--screen-2)]",
                    "children":"Run pre-verification checks"
                }),
                None,
                vec![],
            )?,
            None,
        ),
        Checks::Shown { flag, panel } => (flag, Some(panel)),
    };
    let controls = draw(
        "div",
        json!({"className":"flex flex-col items-start gap-2 sm:items-end"}),
        None,
        vec![control, actions],
    )?;
    let header = draw(
        "header",
        json!({"className":"flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between"}),
        None,
        vec![title, controls],
    )?;
    let mut result = vec![header];
    result.extend(panel);
    Ok(result)
}

pub fn profile<T, E>(
    href: &str,
    profile: Option<Profile<T>>,
    draw: &mut Paint<'_, T, E>,
) -> Result<T, E> {
    let back = draw(
        "Link",
        json!({"href":href,"className":BACK_LINK,"children":"← Back to organizations"}),
        None,
        vec![],
    )?;
    let mut children = Vec::new();
    if let Some(org) = profile {
        let activity = draw(
            "Link",
            json!({"href":org.activity_href,"className":BACK_LINK,"children":"Activity →"}),
            None,
            vec![],
        )?;
        children.push(draw(
            "div",
            json!({"className":"flex items-center justify-between"}),
            None,
            vec![back, activity],
        )?);
        let title = profile_title(
            org.avatar,
            org.name,
            &org.badge_class,
            org.badge,
            org.id,
            draw,
        )?;
        children.extend(profile_header(title, org.checks, org.actions, draw)?);
        children.push(details(
            "Identity",
            ["Type", "Sub-type", "Tax ID", "DUNS number"],
            org.identity,
            None,
            draw,
        )?);
        children.push(details(
            "Contact",
            ["Phone", "Website", "Address"],
            org.contact,
            Some(2),
            draw,
        )?);
        children.push(details(
            "Compliance",
            [
                "Health & safety cert",
                "Animal welfare cert",
                "Fire & emergency cert",
            ],
            org.compliance,
            None,
            draw,
        )?);
        children.push(details(
            "Activity",
            ["Members", "Rating", "Created", "Last updated"],
            org.activity,
            None,
            draw,
        )?);
        children.push(section("Members", org.members, draw)?);
        children.push(section("Internal notes", org.notes, draw)?);
    } else {
        children.push(back);
        children.push(unavailable(draw)?);
    }
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        None,
        children,
    )
}
