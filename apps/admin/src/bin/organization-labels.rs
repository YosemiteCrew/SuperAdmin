mod labels;

use labels::Ordered;
use serde::Serialize;
use superadmin::orgnotes;

#[derive(Serialize)]
enum Icon {
    Medkit,
    Cut,
    Home,
    Business,
}

#[derive(Serialize)]
struct Visual {
    icon: Icon,
    background: &'static str,
    color: &'static str,
}

#[derive(Serialize)]
struct Visuals {
    types: Ordered<Visual>,
    fallback: Visual,
    notes: orgnotes::Limits,
}

const VISUALS: Visuals = Visuals {
    types: Ordered(&[
        (
            "HOSPITAL",
            Visual {
                icon: Icon::Medkit,
                background: "var(--blue-soft)",
                color: "var(--blue-text)",
            },
        ),
        (
            "GROOMER",
            Visual {
                icon: Icon::Cut,
                background: "var(--avatar-violet-bg)",
                color: "var(--avatar-violet-ink)",
            },
        ),
        (
            "BOARDER",
            Visual {
                icon: Icon::Home,
                background: "var(--avatar-amber-bg)",
                color: "var(--avatar-amber-ink)",
            },
        ),
        (
            "BREEDER",
            Visual {
                icon: Icon::Business,
                background: "var(--avatar-green-bg)",
                color: "var(--avatar-green-ink)",
            },
        ),
    ]),
    fallback: Visual {
        icon: Icon::Business,
        background: "var(--screen-2)",
        color: "var(--ink-faint)",
    },
    notes: orgnotes::LIMITS,
};

fn main() -> std::io::Result<()> {
    labels::emit(&VISUALS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn projection_is_current() {
        assert_eq!(
            labels::projection(&VISUALS).unwrap(),
            include_str!("../app/features/organizations/visuals.json")
        );
    }

    #[test]
    fn note_form_and_history_follow_the_organization_limits() {
        assert_eq!(
            json!(VISUALS.notes),
            json!({"history": 50, "characters": 2000})
        );
    }

    #[test]
    fn business_types_keep_their_icons_and_tokens() {
        let expected = [
            ("HOSPITAL", "Medkit", "blue-soft", "blue-text"),
            ("GROOMER", "Cut", "avatar-violet-bg", "avatar-violet-ink"),
            ("BOARDER", "Home", "avatar-amber-bg", "avatar-amber-ink"),
            ("BREEDER", "Business", "avatar-green-bg", "avatar-green-ink"),
        ];
        assert_eq!(VISUALS.types.0.len(), expected.len());
        for ((key, visual), (name, icon, background, color)) in VISUALS.types.0.iter().zip(expected)
        {
            assert_eq!(*key, name);
            assert_eq!(
                json!(visual),
                json!({
                    "icon": icon,
                    "background": format!("var(--{background})"),
                    "color": format!("var(--{color})"),
                })
            );
        }
    }

    #[test]
    fn unknown_types_use_neutral_business_chip() {
        assert_eq!(
            json!(VISUALS.fallback),
            json!({
                "icon": "Business",
                "background": "var(--screen-2)",
                "color": "var(--ink-faint)",
            })
        );
    }
}
