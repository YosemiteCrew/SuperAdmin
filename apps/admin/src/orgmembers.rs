//! Presentation choices for organization membership and avatars.
use serde::Serialize;

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Members {
    Unavailable {
        message: &'static str,
    },
    Empty {
        message: &'static str,
        notice: &'static str,
    },
    List {
        separator: char,
        since: &'static str,
    },
}

pub fn members(available: bool, length: f64, count: f64) -> Members {
    if !available {
        Members::Unavailable {
            message: "Couldn't load the member list. The rest of this page is unaffected.",
        }
    } else if length == 0.0 {
        Members::Empty {
            message: "No active members.",
            notice: if count > 0.0 {
                " The count above disagrees, which means some memberships were not matched — worth reporting."
            } else {
                ""
            },
        }
    } else {
        Members::List {
            separator: '\0',
            since: "Member since ",
        }
    }
}

pub fn use_role_code(is_null: bool, is_undefined: bool) -> bool {
    is_null || is_undefined
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinDate {
    Locale(&'static str),
    Fallback(&'static str),
}

pub fn join_date(invalid: bool) -> JoinDate {
    if invalid {
        JoinDate::Fallback("—")
    } else {
        JoinDate::Locale("en-US")
    }
}

pub fn avatar_dimension(size: f64, icon: bool) -> u8 {
    match (size >= 44.0, icon) {
        (true, true) => 21,
        (true, false) => 14,
        (false, true) => 17,
        (false, false) => 11,
    }
}

pub struct Member<T> {
    pub key: T,
    pub encoded_id: String,
    pub user_id: T,
    pub role: T,
    pub prefix: T,
    pub joined: T,
}

impl<T> Member<T> {
    pub fn render<E>(
        self,
        mut draw: impl FnMut(&str, serde_json::Value, Option<T>, Vec<T>) -> Result<T, E>,
    ) -> Result<T, E> {
        use serde_json::json;
        let account = draw(
            "Link",
            json!({
                "href": format!("/users/{}", self.encoded_id),
                "className": "font-mono text-sm text-ink hover:underline"
            }),
            None,
            vec![self.user_id],
        )?;
        let role = draw(
            "span",
            json!({"className": "text-sm text-ink-2"}),
            None,
            vec![self.role],
        )?;
        let date = draw(
            "span",
            json!({"className": "text-xs text-ink-3"}),
            None,
            vec![self.prefix, self.joined],
        )?;
        draw(
            "li",
            json!({"className": "flex flex-col gap-1 px-5 py-3 sm:flex-row sm:items-baseline sm:justify-between"}),
            Some(self.key),
            vec![account, role, date],
        )
    }
}
