use std::{
    env,
    ffi::{OsStr, OsString},
    process::{Command, ExitCode, Stdio},
};

fn setting(value: Option<OsString>, default: &str) -> OsString {
    value
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.into())
}

fn assertion(url: &OsStr, sha: &OsStr) -> std::io::Result<Command> {
    let admin = std::path::absolute(option_env!("CARGO_MANIFEST_DIR").unwrap_or("apps/admin"))?;
    let mut node = Command::new("node");
    node.arg(admin.join("src/ci/assert-deployed.js"))
        .arg("--url")
        .arg(url)
        .arg("--sha")
        .arg(sha)
        .arg("--timeout")
        .arg(setting(env::var_os("TIMEOUT_SECONDS"), "720"))
        .arg("--interval")
        .arg(setting(env::var_os("INTERVAL_SECONDS"), "15"));
    Ok(node)
}

fn valid_sha(sha: &[u8]) -> bool {
    sha.len() == 40 && sha.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn parse_tip(success: bool, bytes: &[u8]) -> Option<&str> {
    let sha = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if success && valid_sha(sha) {
        std::str::from_utf8(sha).ok()
    } else {
        None
    }
}

fn main_tip() -> Option<String> {
    let mut endpoint = OsString::from("repos/");
    endpoint.push(env::var_os("GITHUB_REPOSITORY").unwrap_or_default());
    endpoint.push("/commits/main");
    let output = Command::new("gh")
        .arg("api")
        .arg(endpoint)
        .args(["--jq", ".sha"])
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;
    parse_tip(output.status.success(), &output.stdout).map(str::to_owned)
}

fn decide(served: bool, expected: &OsStr, lookup: impl FnOnce() -> Option<String>) -> ExitCode {
    if served {
        return ExitCode::SUCCESS;
    }
    let Some(tip) = lookup() else {
        println!("Could not read the current tip of main (got: '').");
        println!("Supersession is unestablished, so this stays a failure.");
        return ExitCode::FAILURE;
    };
    if OsStr::new(&tip) == expected {
        println!("main is still {tip}, so nothing superseded this deploy.");
        return ExitCode::FAILURE;
    }
    println!("SUPERSEDED: main has moved to {tip} since this run started.");
    println!("The deploy for that commit is what should be serving, and its own");
    println!("run asserts it. Not failing on a commit that was replaced.");
    ExitCode::from(3)
}

fn run(
    args: &[OsString],
    launch: impl FnOnce(&OsStr, &OsStr) -> std::io::Result<Option<i32>>,
    lookup: impl FnOnce() -> Option<String>,
) -> ExitCode {
    let [_, url, sha] = args else {
        let name = args
            .first()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("wait-for-deployed-main");
        eprintln!("usage: {name} <health-url> <expected-sha>");
        return ExitCode::FAILURE;
    };
    if url.is_empty() || !valid_sha(sha.as_encoded_bytes()) {
        eprintln!("Expected a health URL and a 40-character lowercase hexadecimal commit.");
        return ExitCode::FAILURE;
    }
    match launch(url, sha) {
        Ok(Some(code @ (0 | 1))) => decide(code == 0, sha, lookup),
        _ => {
            eprintln!("The deployment assertion did not complete normally.");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    run(
        &env::args_os().collect::<Vec<_>>(),
        |url, sha| Ok(assertion(url, sha)?.status()?.code()),
        main_tip,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn settings_default_only_when_absent_or_empty() {
        for default in ["720", "15"] {
            assert_eq!(setting(None, default), default);
            assert_eq!(setting(Some(OsString::new()), default), default);
            for input in ["0", "  ", "7"] {
                assert_eq!(setting(Some(input.into()), default), input);
            }
        }
    }

    #[test]
    fn served_skips_lookup() {
        assert_eq!(
            decide(true, SHA.as_ref(), || panic!("unexpected lookup")),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn unchanged_or_unknown_fails() {
        for tip in [None, Some(SHA.to_owned())] {
            assert_eq!(decide(false, SHA.as_ref(), || tip), ExitCode::FAILURE);
        }
    }

    #[test]
    fn changed_tip_supersedes() {
        assert_eq!(
            decide(false, SHA.as_ref(), || Some("b".repeat(40))),
            ExitCode::from(3)
        );
    }

    #[test]
    fn accepts_single_lowercase_tip() {
        for ending in ["", "\n"] {
            assert_eq!(
                parse_tip(true, format!("{SHA}{ending}").as_bytes()),
                Some(SHA)
            );
        }
    }

    #[test]
    fn failed_lookup_discards_output() {
        assert_eq!(parse_tip(false, SHA.as_bytes()), None);
    }

    #[test]
    fn rejects_ambiguous_or_malformed_output() {
        for raw in [
            String::new(),
            SHA.to_uppercase(),
            "g".repeat(40),
            "a".repeat(39),
            "b".repeat(41),
            format!("{SHA}\n\n"),
            format!("{SHA}\n{SHA}"),
            format!("{SHA}\n::warning::text"),
            format!(" {SHA}"),
            format!("{SHA}\r\n"),
            format!("{SHA}\0"),
        ] {
            assert_eq!(parse_tip(true, raw.as_bytes()), None);
        }
    }

    fn arguments() -> Vec<OsString> {
        vec![
            "wait".into(),
            "https://example.test/api/health".into(),
            SHA.into(),
        ]
    }

    fn reject_before_launch(args: &[OsString]) {
        assert_eq!(
            run(
                args,
                |_, _| panic!("unexpected assertion"),
                || panic!("unexpected lookup")
            ),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn missing_program_or_arguments() {
        let mut args = arguments();
        for n in 0..3 {
            reject_before_launch(&args[..n]);
        }
        args.push("extra".into());
        reject_before_launch(&args);
    }

    #[test]
    fn empty_health_url() {
        let mut args = arguments();
        args[1].clear();
        reject_before_launch(&args);
    }

    #[test]
    fn expected_sha_has_no_line_ending_or_normalization() {
        let mut args = arguments();
        for invalid in [
            String::new(),
            SHA.to_uppercase(),
            "g".repeat(40),
            "a".repeat(39),
            "a".repeat(41),
            format!("{SHA}\n"),
            format!("{SHA}\r"),
            format!(" {SHA}"),
        ] {
            args[2] = invalid.into();
            reject_before_launch(&args);
        }
    }

    #[test]
    fn launch_failure_never_checks_tip() {
        assert_eq!(
            run(
                &arguments(),
                |_, _| Err(std::io::ErrorKind::NotFound.into()),
                || panic!("unexpected lookup")
            ),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn abnormal_exit_never_checks_tip() {
        for status in [None, Some(2), Some(126), Some(127)] {
            assert_eq!(
                run(
                    &arguments(),
                    |_, _| Ok(status),
                    || panic!("unexpected lookup")
                ),
                ExitCode::FAILURE
            );
        }
    }

    #[test]
    fn only_assertion_failure_requests_a_tip() {
        for (code, expected) in [(0, ExitCode::SUCCESS), (1, ExitCode::from(3))] {
            let mut calls = 0;
            let status = run(
                &arguments(),
                |_, _| Ok(Some(code)),
                || {
                    calls += 1;
                    Some("b".repeat(40))
                },
            );
            assert_eq!(calls, code);
            assert_eq!(status, expected);
        }
    }
}
