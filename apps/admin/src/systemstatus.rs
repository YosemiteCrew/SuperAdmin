//! Private health report projection. Samples stay in the runtime that collected them.
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct Latest {
    _max: Timestamp,
}

#[derive(Serialize)]
struct Timestamp {
    #[serde(rename = "createdAt")]
    created_at: bool,
}

pub fn latest() -> Latest {
    Latest {
        _max: Timestamp { created_at: true },
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Users {
    Available,
    Failed,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Field {
    Sample(&'static str),
    Default(&'static str, &'static str),
    Text(&'static str),
    Zero,
    Group(Vec<(&'static str, Field)>),
}

pub fn report(users: Users, roles_available: bool, intake_available: bool) -> Field {
    use Field::*;
    let mut check = vec![
        ("status", Sample("status")),
        ("latencyMs", Sample("latencyMs")),
    ];
    let total = match users {
        Users::Available => Sample("totalUsers"),
        Users::Failed => {
            check.push(("error", Sample("message")));
            Zero
        }
        Users::Unknown => {
            check.push(("error", Text("Unknown error")));
            Zero
        }
    };
    let newest = if intake_available {
        Sample("newest")
    } else {
        Text("unavailable")
    };
    let admins = if roles_available {
        Sample("adminCount")
    } else {
        Zero
    };
    Group(vec![
        ("supertokens", Group(check)),
        (
            "contactIntake",
            Group(vec![
                ("keyConfigured", Sample("contactConfigured")),
                ("newestSubmissionAt", newest),
            ]),
        ),
        (
            "consentIntake",
            Group(vec![("keyConfigured", Sample("consentConfigured"))]),
        ),
        ("totalUsers", total),
        ("adminCount", admins),
        ("memory", Sample("memory")),
        ("uptimeSec", Sample("uptimeSec")),
        ("nodeVersion", Sample("nodeVersion")),
        ("env", Default("env", "development")),
        ("buildSha", Default("buildSha", "local")),
    ])
}
