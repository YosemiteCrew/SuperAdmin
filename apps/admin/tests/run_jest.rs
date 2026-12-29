#![cfg(unix)]

use std::{
    env, fs,
    hash::{BuildHasher, RandomState},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    process::{Command, Stdio},
};

fn launch(ci: Option<&str>, args: &[&str], stub: Option<&str>) -> (i32, String, String) {
    let id = RandomState::new().hash_one(());
    let dir = env::temp_dir().join(format!("run-jest-{id:016x}"));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    if let Some(script) = stub {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(dir.join("jest"))
            .unwrap();
        writeln!(file, "#!/bin/sh\n{script}").unwrap();
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_run-jest"));
    command
        .env_clear()
        .env("PATH", &dir)
        .current_dir(&dir)
        .args(args);
    if let Some(value) = ci {
        command.env("CI", value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(b"fixture\n");
    let output = child.wait_with_output().unwrap();
    fs::remove_dir_all(dir).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn package_tests_use_the_targeted_runner_after_building_the_addon() {
    let package: serde_json::Value = serde_json::from_str(include_str!("../package.json")).unwrap();
    assert_eq!(
        package["scripts"]["test"],
        "pnpm run native && cargo run --quiet --locked --features node --bin run-jest --"
    );
}

#[test]
fn blocks_untargeted_runs_before_spawn() {
    for ci in [None, Some(""), Some("1"), Some("TRUE"), Some("true ")] {
        let result = launch(
            ci,
            &["--watchAll=true", "--watch", "x--testRegex", "--testPath"],
            Some("echo unexpected"),
        );
        assert_eq!(
            result,
            (
                1,
                String::new(),
                "\n❌ Full test suite run blocked. Pass --testPathPatterns=<file> to target tests.\n   Use test:ci or test:coverage scripts for full-suite CI runs.\n\n".into()
            )
        );
    }
}

#[test]
fn exact_ci_allows_an_empty_argument_list() {
    assert_eq!(
        launch(Some("true"), &[], Some("echo ok")),
        (0, "ok\n".into(), String::new())
    );
}

#[test]
fn accepts_prefixes_but_requires_exact_watch_all() {
    for arg in [
        "--testPathPattern",
        "--testPathPatterns=x",
        "--testPathPatternExtra",
        "--testRegex",
        "--testRegex=x",
        "--testRegexExtra",
        "--watchAll",
    ] {
        assert_eq!(
            launch(Some("false"), &[arg], Some("echo ran")),
            (0, "ran\n".into(), String::new()),
            "{arg}"
        );
    }
}

#[test]
fn forwards_arguments_streams_and_working_directory() {
    let stub = r#"test "$PWD" = "$PATH" || exit 44
read -r line
printf '%s\n' "$line" >&2
printf '<%s>\n' "$@""#;
    let result = launch(
        None,
        &["Å β", "--testRegex=^a.*$", "", "--", "$HOME", "*.tsx", "--"],
        Some(stub),
    );
    assert_eq!(
        result,
        (
            0,
            "<Å β>\n<--testRegex=^a.*$>\n<>\n<-->\n<$HOME>\n<*.tsx>\n<-->\n".into(),
            "fixture\n".into()
        )
    );
}

#[test]
fn preserves_nonzero_exit_codes() {
    for code in [3, 127, 137, 255] {
        assert_eq!(
            launch(Some("true"), &[], Some(&format!("exit {code}"))),
            (code, String::new(), String::new())
        );
    }
}

#[test]
fn missing_executable_is_a_handled_failure() {
    assert_eq!(
        launch(None, &["--watchAll"], None),
        (
            1,
            String::new(),
            "\n❌ Could not start jest: spawn jest ENOENT\n\n".into()
        )
    );
}

#[test]
fn names_self_terminating_child_signals() {
    for signal in ["KILL", "TERM", "HUP"] {
        let result = launch(
            None,
            &["--testRegex=x"],
            Some(&format!("kill -{signal} $$")),
        );
        assert_eq!(
            result,
            (
                1,
                String::new(),
                format!("\n❌ jest was terminated by SIG{signal}. Reporting a failed run.\n\n")
            )
        );
    }
}
