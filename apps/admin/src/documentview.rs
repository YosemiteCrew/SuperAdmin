use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BodySlot {
    Skip,
    Provider,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentView {
    pub title_prefix: &'static str,
    pub description: &'static str,
    pub icons: Icons,
    pub lang: &'static str,
    pub suppress_hydration_warning: bool,
    pub body: [BodySlot; 2],
}

#[derive(Serialize)]
pub struct Icons {
    pub icon: &'static str,
    pub shortcut: &'static str,
    pub apple: &'static str,
}

pub fn document_view() -> DocumentView {
    const LOGO: &str = "/yosemite-crew-logo.png?v=2";
    DocumentView {
        title_prefix: "%s - ",
        description: "Yosemite Crew internal management dashboard",
        icons: Icons {
            icon: LOGO,
            shortcut: LOGO,
            apple: LOGO,
        },
        lang: "en",
        suppress_hydration_warning: true,
        body: [BodySlot::Skip, BodySlot::Provider],
    }
}

#[derive(Serialize)]
pub struct SkipLink {
    pub href: &'static str,
    pub label: &'static str,
}

pub fn skip_link() -> SkipLink {
    SkipLink {
        href: "#main-content",
        label: "Skip to main content",
    }
}
