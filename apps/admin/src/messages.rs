use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub notify_on_events: bool,
    pub revalidate: &'static str,
}

pub fn settings(empty: bool, valid: bool, checked: bool) -> Result<Settings, &'static str> {
    if !empty && !valid {
        return Err("Enter a valid Discord webhook URL.");
    }
    Ok(Settings {
        notify_on_events: checked,
        revalidate: "/crm/discord",
    })
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum SendPlan {
    Reject { error: &'static str },
    Send { fallback: &'static str },
}

pub fn test(valid: bool) -> SendPlan {
    if valid {
        SendPlan::Send {
            fallback: "Webhook test failed.",
        }
    } else {
        SendPlan::Reject {
            error: "Save a valid webhook URL first.",
        }
    }
}

pub fn broadcast(trimmed_units: f64) -> SendPlan {
    if trimmed_units >= 2.0 {
        SendPlan::Send {
            fallback: "Failed to send message.",
        }
    } else {
        SendPlan::Reject {
            error: "Message cannot be empty.",
        }
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    pub webhook_url: &'static str,
    pub channel_name: &'static str,
    pub notify_on_events: bool,
}

pub fn defaults(has_string: bool, has_boolean: bool) -> Option<Defaults> {
    (!(has_string && has_boolean)).then(Defaults::default)
}

pub const INVALID: &str = "Discord webhook URL is invalid. Save a valid webhook URL first.";
pub const MISSING: &str = "Discord webhook URL is not configured.";

pub fn delivery(configured: bool, automatic: bool, enabled: bool) -> Result<bool, &'static str> {
    if automatic {
        Ok(configured && enabled)
    } else if configured {
        Ok(true)
    } else {
        Err(MISSING)
    }
}

pub fn failure_prefix(ok: bool) -> Option<&'static str> {
    (!ok).then_some("Discord webhook failed")
}
