use serde::Serialize;
use serde_json::{Value, json};

pub fn sign_in_view() -> Value {
    json!({
        "title": "Sign in",
        "subtitle": "The panel that runs the platform.",
        "email": {"id": "auth-signin-email", "label": "Email", "type": "email", "autoComplete": "email"},
        "password": {"id": "auth-signin-password", "label": "Password", "autoComplete": "current-password",
                     "show": "Show password", "hide": "Hide password"},
        "incorrect": "Incorrect email or password.",
        "failure": "Something went wrong. Please try again.",
        "submit": "Sign in",
        "pending": "Signing in...",
        "help": "Public sign-up is disabled. Access is granted by an existing super admin.",
    })
}

#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum GuestProps {
    Image {
        src: &'static str,
        alt: &'static str,
        width: u32,
        height: u32,
        priority: bool,
        style: Value,
    },
    Link {
        href: &'static str,
        #[serde(rename = "aria-label")]
        label: &'static str,
        class_name: &'static str,
    },
    Main {
        id: &'static str,
        class_name: &'static str,
        tab_index: i32,
    },
    Other(Value),
}

pub fn guest_layout<T, E>(
    mut element: impl FnMut(&'static str, GuestProps, Vec<T>) -> Result<T, E>,
) -> Result<T, E> {
    let logo = element(
        "Image",
        GuestProps::Image {
            src: "/yosemite-crew-logo.png",
            alt: "Yosemite Crew",
            width: 52,
            height: 52,
            priority: true,
            style: json!({"width": "auto"}),
        },
        vec![],
    )?;
    let wordmark = element(
        "span",
        GuestProps::Other(json!({
            "className": "yc-auth-guest-wordmark", "children": "Super Admin"
        })),
        vec![],
    )?;
    let home = element(
        "Link",
        GuestProps::Link {
            href: "/auth",
            label: "Yosemite Crew Super Admin home",
            class_name: "yc-auth-guest-logo",
        },
        vec![logo, wordmark],
    )?;
    let header = element(
        "header",
        GuestProps::Other(json!({"className":"yc-auth-guest-header"})),
        vec![home],
    )?;
    let stage = element(
        "main",
        GuestProps::Main {
            id: "main-content",
            class_name: "yc-auth-stage",
            tab_index: -1,
        },
        vec![],
    )?;
    element(
        "div",
        GuestProps::Other(json!({"className":"yc-auth-shell"})),
        vec![header, stage],
    )
}
