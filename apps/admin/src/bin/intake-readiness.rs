use serde_json::Value;
use std::{env, fs, process::ExitCode};

const INTAKES: [&str; 2] = ["contact", "consent"];
const USAGE: &str =
    "usage: intake-readiness <health.json> <expected-sha> [--require contact[,consent]]";

fn required_names(list: &str) -> Result<Vec<&str>, String> {
    let mut names = Vec::new();
    for name in list.split(',') {
        if name.is_empty() {
            return Err("--require must name at least one intake".into());
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let unknown: Vec<_> = names
        .iter()
        .copied()
        .filter(|n| !INTAKES.contains(n))
        .collect();
    if !unknown.is_empty() {
        return Err(format!("unknown intake name: {}", unknown.join(", ")));
    }
    Ok(names)
}

fn check(body: &Value, expected: &str, required: &[&str]) -> Result<ExitCode, String> {
    let object = body.as_object().ok_or("body is not a JSON object")?;
    let live = object
        .get("buildSha")
        .and_then(Value::as_str)
        .filter(|s| !superadmin::trim(s).is_empty())
        .ok_or("buildSha is absent or empty, so this deployment cannot be attributed")?;
    let intake = object
        .get("intake")
        .and_then(Value::as_object)
        .ok_or("intake is absent or not an object")?;

    if live != expected {
        println!("intake-readiness: NOT_DEPLOYED - expected {expected}, live {live}.");
        return Ok(ExitCode::SUCCESS);
    }
    let configured = |name: &str| intake.get(name).and_then(Value::as_str) == Some("configured");
    let missing: Vec<_> = required
        .iter()
        .copied()
        .filter(|name| !configured(name))
        .collect();
    let status = if missing.is_empty() {
        let suffix = if required.len() == INTAKES.len() {
            String::new()
        } else {
            format!(" {}", required.join(" and "))
        };
        println!("intake-readiness: DEPLOYED_OK - {live} live, intake{suffix} configured.");
        ExitCode::SUCCESS
    } else {
        let fields = missing.join(" and ");
        println!(
            "intake-readiness: DEPLOYED_BUT_UNCONFIGURED - {live} live, intake {fields} not configured."
        );
        ExitCode::FAILURE
    };
    for name in INTAKES {
        if !required.contains(&name) {
            let state = if configured(name) {
                "configured"
            } else {
                "unconfigured"
            };
            println!("intake-readiness: INFO - intake {name} is {state} (not required).");
        }
    }
    Ok(status)
}

fn run() -> Result<ExitCode, String> {
    let mut args = env::args().skip(1);
    let mut positional = Vec::new();
    let mut list = None;
    while let Some(arg) = args.next() {
        if arg == "--" {
            positional.extend(args);
            break;
        } else if arg == "--require" {
            list = Some(args.next().filter(|s| !s.starts_with('-')).ok_or(USAGE)?);
        } else if let Some(names) = arg.strip_prefix("--require=") {
            list = Some(names.to_owned());
        } else if arg.starts_with('-') && arg != "-" {
            return Err(format!("Unknown option '{arg}'"));
        } else {
            positional.push(arg);
        }
    }
    let [path, expected, ..] = positional.as_slice() else {
        return Err(USAGE.into());
    };
    if path.is_empty() || expected.is_empty() {
        return Err(USAGE.into());
    }
    let required = list
        .as_deref()
        .map(required_names)
        .transpose()?
        .unwrap_or_else(|| INTAKES.to_vec());
    let body = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or("health response was not parseable JSON")?;
    check(&body, expected, &required)
}

fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(reason) => {
            eprintln!("intake-readiness: could not run - {reason}.");
            if env::var("CI").as_deref() == Ok("true") {
                eprintln!(
                    "intake-readiness: exit 2 - an assertion that did not run is red, not clean."
                );
            }
            ExitCode::from(2)
        }
    }
}
