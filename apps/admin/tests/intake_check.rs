use serde_json::{Value, json};
use std::{
    env, fs,
    process::{self, Command, Output},
    thread,
};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const UNATTRIBUTED: &str = "buildSha is absent or empty, so this deployment cannot be attributed";

fn health(contact: &str, consent: &str) -> Value {
    json!({"buildSha":SHA,"intake":{"contact":contact,"consent":consent}})
}

fn run(body: Option<&str>, required: Option<&str>) -> Output {
    let dir = env::temp_dir().join(format!(
        "intake-{}-{:?}",
        process::id(),
        thread::current().id()
    ));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_intake-readiness"));
    command.env_clear().current_dir(&dir);
    if let Some(body) = body {
        fs::write(dir.join("health.json"), body).unwrap();
        command.args(["health.json", SHA]);
    }
    if let Some(names) = required {
        command.args(["--require", names]);
    }
    let result = command.output();
    fs::remove_dir_all(dir).unwrap();
    result.unwrap()
}

fn rejected(output: Output, reason: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!("intake-readiness: could not run - {reason}.\n")
    );
}

fn report(body: Value, required: Option<&str>, code: i32, message: String) {
    let output = run(Some(&body.to_string()), required);
    assert_eq!(output.status.code(), Some(code));
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("intake-readiness: {message}\n")
    );
}

fn missing(names: &str) -> String {
    format!("DEPLOYED_BUT_UNCONFIGURED - {SHA} live, intake {names} not configured.")
}

#[test]
fn malformed_response() {
    rejected(
        run(Some("<html>gate</html>"), None),
        "health response was not parseable JSON",
    );
}

#[test]
fn missing_revision() {
    let mut body = health("configured", "configured");
    body.as_object_mut().unwrap().remove("buildSha");
    rejected(run(Some(&body.to_string()), None), UNATTRIBUTED);
}

#[test]
fn blank_revision() {
    for value in ["", " \t", "\u{feff}"] {
        let mut body = health("configured", "configured");
        body["buildSha"] = json!(value);
        rejected(run(Some(&body.to_string()), None), UNATTRIBUTED);
    }
}

#[test]
fn missing_intake() {
    let body = json!({"buildSha":SHA});
    rejected(
        run(Some(&body.to_string()), None),
        "intake is absent or not an object",
    );
}

#[test]
fn different_deployment() {
    let mut body = health("unconfigured", "unconfigured");
    body["buildSha"] = json!(OTHER);
    report(
        body,
        None,
        0,
        format!("NOT_DEPLOYED - expected {SHA}, live {OTHER}."),
    );
}

#[test]
fn both_configured() {
    report(
        health("configured", "configured"),
        None,
        0,
        format!("DEPLOYED_OK - {SHA} live, intake configured."),
    );
}

#[test]
fn contact_missing_by_default() {
    report(
        health("unconfigured", "configured"),
        None,
        1,
        missing("contact"),
    );
}

#[test]
fn consent_missing_by_default() {
    report(
        health("configured", "unconfigured"),
        None,
        1,
        missing("consent"),
    );
}

#[test]
fn optional_consent() {
    report(
        health("configured", "unconfigured"),
        Some("contact"),
        0,
        format!(
            "DEPLOYED_OK - {SHA} live, intake contact configured.\nintake-readiness: INFO - intake consent is unconfigured (not required)."
        ),
    );
}

#[test]
fn required_contact() {
    report(
        health("unconfigured", "configured"),
        Some("contact"),
        1,
        format!(
            "{}\nintake-readiness: INFO - intake consent is configured (not required).",
            missing("contact")
        ),
    );
}

#[test]
fn unknown_requirement() {
    let body = health("configured", "configured");
    rejected(
        run(Some(&body.to_string()), Some("bogus")),
        "unknown intake name: bogus",
    );
}

#[test]
fn both_required() {
    report(
        health("unconfigured", "unconfigured"),
        Some("contact,consent"),
        1,
        missing("contact and consent"),
    );
}

#[test]
fn unknown_state() {
    report(health("unknown", "configured"), None, 1, missing("contact"));
}

#[test]
fn missing_arguments() {
    rejected(
        run(None, None),
        "usage: intake-readiness <health.json> <expected-sha> [--require contact[,consent]]",
    );
}
