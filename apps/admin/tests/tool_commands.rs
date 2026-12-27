#![cfg(unix)]

use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

const ANALYZE: &str = env!("CARGO_BIN_EXE_analyze");
const WAIT: &str = env!("CARGO_BIN_EXE_wait-for-deployed-main");
const ADMIN: &str = env!("CARGO_MANIFEST_DIR");
const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const URL: &str = "fixture path?q=a=b";

struct Tools(PathBuf);

impl Tools {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "tool-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }

    fn stub(&self, name: &str, body: &str) {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(self.0.join(name))
            .unwrap();
        writeln!(
            file,
            r#"#!/bin/sh
set -eu
printf '%s\0' '{name}' "${{SONAR_TOKEN:+present}}" "$@" >> "$PATH/log"
{body}"#
        )
        .unwrap();
    }

    fn check(
        &self,
        exe: &str,
        args: &[&str],
        vars: &[(&str, &str)],
        code: i32,
        calls: &[&str],
    ) -> (String, String) {
        let result = Command::new(exe)
            .env_clear()
            .env("PATH", &self.0)
            .envs(vars.iter().copied())
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code));
        let log = self.0.join("log");
        if calls.is_empty() {
            assert!(!log.try_exists().unwrap());
        } else {
            assert_eq!(
                fs::read(log).unwrap(),
                format!("{}\0", calls.join("\0")).as_bytes()
            );
        }
        (
            String::from_utf8(result.stdout).unwrap(),
            String::from_utf8(result.stderr).unwrap(),
        )
    }

    fn scan(
        &self,
        vars: &[(&str, &str)],
        code: i32,
        extra: &[&str],
        lookup: bool,
    ) -> (String, String) {
        let repo = Path::new(ADMIN).parent().unwrap().parent().unwrap();
        let script = repo.join("node_modules/sonarqube-scanner/bin/sonar-scanner.js");
        let project = format!("sonar.projectBaseDir={ADMIN}");
        let mut calls = vec![];
        if lookup {
            calls.extend(["git", "", "rev-parse", "--abbrev-ref", "HEAD"]);
        }
        calls.extend([
            "node",
            "present",
            script.to_str().unwrap(),
            "-D",
            "sonar.host.url=https://sonarcloud.io",
            "-D",
            &project,
        ]);
        calls.extend_from_slice(extra);
        self.check(ANALYZE, &[], vars, code, &calls)
    }

    fn scanner_output(&self, vars: &[(&str, &str)], code: i32, extra: &[&str], lookup: bool) {
        let (out, err) = self.scan(vars, code, extra, lookup);
        assert!(out.ends_with("scanner output\n"));
        assert_eq!(err, "scanner diagnostic\n");
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const TOKEN: (&str, &str) = ("SONAR_TOKEN", "fixture");
const KEY: (&str, &str) = ("SONAR_PR_KEY", "17");
const SCANNER: &str = "echo 'scanner output'; echo 'scanner diagnostic' >&2";

#[test]
fn missing_marker_stops_before_lookup() {
    for vars in [vec![KEY], vec![KEY, ("SONAR_TOKEN", "")]] {
        let t = Tools::new();
        t.stub("git", "exit 0");
        t.stub("node", "exit 0");
        let (out, err) = t.check(ANALYZE, &[], &vars, 1, &[]);
        assert!(out.is_empty() && err.contains("SONAR_TOKEN env var is not set."));
    }
}

#[test]
fn main_forwards_scanner_status() {
    let t = Tools::new();
    t.stub("git", "exit 1");
    t.stub("node", &format!("{SCANNER}; exit 27"));
    t.scanner_output(&[TOKEN, ("SONAR_PR_BRANCH", "ignored")], 27, &[], false);
}

#[test]
fn explicit_branch_skips_git() {
    let t = Tools::new();
    t.stub("git", "echo wrong");
    t.stub("node", SCANNER);
    t.scanner_output(
        &[
            TOKEN,
            KEY,
            ("SONAR_PR_BRANCH", "topic = one"),
            ("SONAR_PR_BASE", "base = two"),
        ],
        0,
        &[
            "-D",
            "sonar.pullrequest.key=17",
            "-D",
            "sonar.pullrequest.branch=topic = one",
            "-D",
            "sonar.pullrequest.base=base = two",
        ],
        false,
    );
}

#[test]
fn lookup_trims_branch_and_omits_marker() {
    let t = Tools::new();
    t.stub("git", "echo '  feature = abc  '");
    t.stub("node", SCANNER);
    t.scanner_output(
        &[TOKEN, KEY],
        0,
        &[
            "-D",
            "sonar.pullrequest.key=17",
            "-D",
            "sonar.pullrequest.branch=feature = abc",
            "-D",
            "sonar.pullrequest.base=main",
        ],
        true,
    );
}

#[test]
fn failed_lookup_blocks_scanner() {
    let t = Tools::new();
    t.stub("git", "echo misleading; exit 2");
    t.stub("node", "exit 0");
    let (_, err) = t.check(
        ANALYZE,
        &[],
        &[TOKEN, KEY],
        1,
        &["git", "", "rev-parse", "--abbrev-ref", "HEAD"],
    );
    assert!(err.contains("PR mode needs a source branch"));
}

#[test]
fn scanner_signal_is_failure() {
    let t = Tools::new();
    t.stub("node", "kill -TERM $$");
    let (_, err) = t.scan(&[TOKEN], 1, &[], false);
    assert_eq!(err, "Scanner terminated abnormally.\n");
}

fn assertion(timeout: &'static str, interval: &'static str) -> Vec<&'static str> {
    vec![
        "node",
        "",
        concat!(env!("CARGO_MANIFEST_DIR"), "/src/ci/assert-deployed.js"),
        "--url",
        URL,
        "--sha",
        SHA,
        "--timeout",
        timeout,
        "--interval",
        interval,
    ]
}

#[test]
fn served_skips_tip_and_preserves_options() {
    let t = Tools::new();
    t.stub("node", "echo served");
    t.stub("gh", "exit 1");
    let (out, err) = t.check(
        WAIT,
        &[URL, SHA],
        &[("TIMEOUT_SECONDS", "31"), ("INTERVAL_SECONDS", "2")],
        0,
        &assertion("31", "2"),
    );
    assert_eq!((out.as_str(), err.as_str()), ("served\n", ""));
}

#[test]
fn invalid_arguments_launch_nothing() {
    for args in [
        vec![],
        vec![URL],
        vec!["", SHA],
        vec![URL, "bad"],
        vec![URL, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"],
        vec![URL, SHA, "more"],
    ] {
        let t = Tools::new();
        t.stub("node", "exit 1");
        t.stub("gh", "exit 0");
        let (out, err) = t.check(WAIT, &args, &[], 1, &[]);
        assert!(out.is_empty());
        if args.len() == 2 {
            assert_eq!(
                err,
                "Expected a health URL and a 40-character lowercase hexadecimal commit.\n"
            );
        } else {
            assert_eq!(err, format!("usage: {WAIT} <health-url> <expected-sha>\n"));
        }
    }
}

#[test]
fn abnormal_assertions_never_check_tip() {
    for body in [
        None,
        Some("exit 2"),
        Some("exit 127"),
        Some("kill -TERM $$"),
    ] {
        let t = Tools::new();
        t.stub("gh", &format!("echo {OTHER}"));
        let mut calls = vec![];
        if let Some(script) = body {
            t.stub("node", script);
            calls = assertion("720", "15");
        }
        let (out, err) = t.check(WAIT, &[URL, SHA], &[], 1, &calls);
        assert!(out.is_empty());
        assert_eq!(err, "The deployment assertion did not complete normally.\n");
    }
}

fn tip(body: Option<&str>, code: i32) -> String {
    let t = Tools::new();
    t.stub("node", "exit 1");
    let mut calls = assertion("720", "15");
    if let Some(script) = body {
        t.stub("gh", script);
        calls.extend([
            "gh",
            "",
            "api",
            "repos/test/a=b/commits/main",
            "--jq",
            ".sha",
        ]);
    }
    let (out, err) = t.check(
        WAIT,
        &[URL, SHA],
        &[("GITHUB_REPOSITORY", "test/a=b")],
        code,
        &calls,
    );
    assert!(err.is_empty());
    out
}

#[test]
fn only_changed_tip_supersedes() {
    assert_eq!(
        tip(Some(&format!("echo {SHA}")), 1),
        format!("main is still {SHA}, so nothing superseded this deploy.\n")
    );
    assert_eq!(
        tip(Some(&format!("echo {OTHER}")), 3),
        format!(
            "SUPERSEDED: main has moved to {OTHER} since this run started.\nThe deploy for that commit is what should be serving, and its own\nrun asserts it. Not failing on a commit that was replaced.\n"
        )
    );
}

#[test]
fn failed_or_invalid_tip_stays_failed() {
    for body in [
        None,
        Some("echo bad"),
        Some("exit 0"),
        Some(&format!("echo {OTHER}; exit 1")),
        Some(&format!("echo {OTHER}; echo")),
    ] {
        assert_eq!(
            tip(body, 1),
            "Could not read the current tip of main (got: '').\nSupersession is unestablished, so this stays a failure.\n"
        );
    }
}
