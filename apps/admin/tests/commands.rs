use std::process::Command;

fn readiness(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_intake-readiness"))
        .args(args)
        .env("CI", "true")
        .output()
        .unwrap()
}

#[test]
fn rejects_empty_requirements_and_unknown_options() {
    for (flag, message) in [
        ("--require=contact,", "at least one intake"),
        ("--required", "Unknown option"),
        ("--require", "usage:"),
    ] {
        let run = readiness(&["unused", "revision", flag]);
        assert_eq!(run.status.code(), Some(2));
        let error = String::from_utf8(run.stderr).unwrap();
        assert!(error.contains(message), "{error}");
        assert!(error.contains("exit 2"));
        assert!(run.stdout.is_empty());
    }
}

#[test]
fn deduplicates_requested_fields_and_reports_optional_state() {
    let run = readiness(&[
        "--require=consent,consent",
        "--",
        "tests/ready.json",
        "revision",
    ]);
    assert!(run.status.success());
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        concat!(
            "intake-readiness: DEPLOYED_OK - revision live, intake consent configured.\n",
            "intake-readiness: INFO - intake contact is configured (not required).\n"
        )
    );
}

#[test]
fn cannot_name_a_release_when_git_cannot_read_the_commit() {
    let run = Command::new(env!("CARGO_BIN_EXE_release-tag"))
        .env("GIT_DIR", "tests/ready.json")
        .env("RELEASE_DATE", "2026.12.26")
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(1));
    assert!(run.stdout.is_empty());
    assert!(
        String::from_utf8(run.stderr)
            .unwrap()
            .contains("git failed")
    );
}
