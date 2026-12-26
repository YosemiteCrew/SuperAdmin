use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub enum Campaign {
    Compose,
    Discord,
}

type Draw<'a, T, E> = dyn FnMut(&'static str, Value, Vec<T>) -> Result<T, E> + 'a;

pub fn dashboard<T, E>(draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let sidebar = draw("Sidebar", json!({}), vec![])?;
    let header = draw("Header", json!({}), vec![])?;
    let children = draw("Children", json!({}), vec![])?;
    let content = draw(
        "main",
        json!({"id":"main-content", "className":"shellContent", "tabIndex":-1}),
        vec![children],
    )?;
    let main = draw(
        "div",
        json!({"className":"shellMain"}),
        vec![header, content],
    )?;
    let palette = draw("CommandPalette", json!({}), vec![])?;
    draw(
        "div",
        json!({"className":"shellRoot"}),
        vec![sidebar, main, palette],
    )
}

pub fn campaign<T, E>(screen: Campaign, draw: &mut Draw<'_, T, E>) -> Result<T, E> {
    let back = draw(
        "Link",
        json!({
            "href":"/crm",
            "className":"inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-[color:var(--ink-muted)] transition-colors hover:text-[color:var(--ink)]",
            "children":"← Back to CRM",
        }),
        vec![],
    )?;
    let (title, slot) = match screen {
        Campaign::Compose => ("New campaign", "ComposeForm"),
        Campaign::Discord => ("Discord", "DiscordSettings"),
    };
    let heading = draw(
        "h1",
        json!({
            "className":"font-[family-name:var(--font-serif-display)] text-[28px] font-normal leading-tight tracking-[-0.015em] text-[color:var(--ink)]",
            "children":title,
        }),
        vec![],
    )?;
    let intro = match screen {
        Campaign::Compose => heading,
        Campaign::Discord => {
            let description = draw(
                "p",
                json!({
                    "className":"text-[13.5px] text-[color:var(--ink-muted)]",
                    "children":"Post campaign notifications and manual announcements to your Discord channel.",
                }),
                vec![],
            )?;
            draw(
                "div",
                json!({"className":"flex flex-col gap-[3px]"}),
                vec![heading, description],
            )?
        }
    };
    let header = draw(
        "header",
        json!({"className":"flex flex-col gap-2"}),
        vec![back, intro],
    )?;
    let body = draw(slot, json!({}), vec![])?;
    draw(
        "div",
        json!({"className":"flex flex-col gap-[22px]"}),
        vec![header, body],
    )
}
