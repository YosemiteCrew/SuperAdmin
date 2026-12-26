#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Request,
    Public,
}

pub fn same_origin<T: Eq, E>(
    present: bool,
    mut resolve: impl FnMut(Origin) -> Result<T, E>,
) -> bool {
    if !present {
        return true;
    }
    let Ok(request) = resolve(Origin::Request) else {
        return false;
    };
    resolve(Origin::Public).is_ok_and(|public| request == public)
}

const COOKIES: [(&str, &str); 5] = [
    ("sAccessToken", "/"),
    ("sRefreshToken", "/api/auth/session/refresh"),
    ("sFrontToken", "/"),
    ("sAntiCsrf", "/api/auth"),
    ("st-last-access-token-update", "/"),
];

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Deny(u16, &'static str),
    RedirectToAuth,
    Append(&'static str, String),
}

pub fn respond<E>(
    allowed: bool,
    production: bool,
    mut emit: impl FnMut(Effect) -> Result<(), E>,
) -> Result<(), E> {
    if !allowed {
        return emit(Effect::Deny(403, "Cross-origin request refused"));
    }

    emit(Effect::RedirectToAuth)?;
    let secure = if production { "; Secure" } else { "" };
    for (name, path) in COOKIES {
        let value = format!(
            "{name}=; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path={path}; HttpOnly; SameSite=Lax{secure}"
        );
        emit(Effect::Append("Set-Cookie", value))?;
    }
    Ok(())
}
