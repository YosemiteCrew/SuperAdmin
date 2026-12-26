//! Display choices for organization checks and backend navigation.
use serde::Serialize;

#[derive(Serialize)]
pub struct Panel {
    pub heading: &'static str,
    pub reminder: &'static str,
    pub icons: Icons,
}

#[derive(Serialize)]
pub struct Icons {
    pub pass: char,
    pub warn: char,
    pub fail: char,
    pub skipped: char,
}

pub fn panel() -> Panel {
    Panel {
        heading: "Pre-verification checks",
        reminder: "Automated signals only — confirm authoritative details (tax ID, licences) before verifying.",
        icons: Icons {
            pass: '✓',
            warn: '!',
            fail: '✕',
            skipped: '–',
        },
    }
}

#[derive(Serialize)]
pub struct Badge {
    pub title: &'static str,
    pub prefix: &'static str,
}

pub fn badge(corroborated: bool) -> Badge {
    Badge {
        title: "Automatic pre-verification of the details this business entered",
        prefix: if corroborated { "✓ " } else { "" },
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Tab {
    Disabled { title: &'static str },
    Current { aria: &'static str },
    Link,
}

pub fn tab(configured: bool, selected: bool, production: bool) -> Tab {
    if !configured {
        Tab::Disabled {
            title: if production {
                "Not configured on this host — set NEXT_PUBLIC_API_URL"
            } else {
                "Not configured on this host — set NEXT_PUBLIC_DEV_API_URL"
            },
        }
    } else if selected {
        Tab::Current { aria: "page" }
    } else {
        Tab::Link
    }
}
