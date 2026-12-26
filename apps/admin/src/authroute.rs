use serde::Serialize;

const WINDOW_MS: f64 = 60_000.0;
const MAX_REQUESTS: f64 = 20.0;
const RETENTION_MS: f64 = WINDOW_MS * 2.0;

pub struct Window {
    pub start: f64,
    pub count: f64,
}

pub struct Decision {
    pub window: Window,
    pub allowed: bool,
    pub remaining: f64,
    pub reset_ms: f64,
    pub sweep_ms: Option<f64>,
}

pub fn check(now: f64, previous: Option<Window>, oldest: f64) -> Decision {
    let mut window = previous.unwrap_or(Window {
        start: now,
        count: 0.0,
    });
    if now - window.start > WINDOW_MS {
        window = Window {
            start: now,
            count: 0.0,
        };
    }
    window.count += 1.0;
    Decision {
        allowed: window.count <= MAX_REQUESTS,
        remaining: (MAX_REQUESTS - window.count).max(0.0),
        reset_ms: window.start + WINDOW_MS,
        sweep_ms: (now - oldest > RETENTION_MS).then_some(RETENTION_MS),
        window,
    }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum LimitBody {
    Auth { message: &'static str },
    Bucket { error: &'static str },
}

pub struct Rejection {
    pub body: LimitBody,
    pub status: u16,
    pub retry_seconds: f64,
}

pub fn rejection(auth: bool, reset_ms: f64, now: f64) -> Rejection {
    let message = "Too many requests";
    Rejection {
        body: if auth {
            LimitBody::Auth { message }
        } else {
            LimitBody::Bucket { error: message }
        },
        status: 429,
        retry_seconds: ((reset_ms - now) / 1000.0).ceil(),
    }
}

pub fn cache_fallback(present: bool) -> Option<&'static str> {
    (!present).then_some("no-cache, no-store, max-age=0, must-revalidate")
}

pub fn expirations(pathname: &str) -> Option<[String; 5]> {
    (pathname == "/api/auth/signout").then(|| {
        [
            "sAccessToken",
            "sRefreshToken",
            "sFrontToken",
            "sAntiCsrf",
            "st-last-access-token-update",
        ]
        .map(|name| format!("{name}=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/; HttpOnly"))
    })
}
