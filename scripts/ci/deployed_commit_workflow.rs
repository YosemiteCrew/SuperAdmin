use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink},
    path::PathBuf,
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
};

const WORKFLOW: &str = include_str!("../../.github/workflows/deployed-commit.yml");
const SCRIPT: &str = "scripts/ci/wait-for-deployed-main.sh";
const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MOVED: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ORIGIN: &str = "https://example.test";
const HEALTH: &str = "https://example.test/api/health";

fn step() -> String {
    let (_, block) = WORKFLOW
        .split_once("      - name: Wait for the deployed commit to match\n")
        .unwrap();
    let (_, body) = block.split_once("        run: |\n").unwrap();
    body.lines()
        .take_while(|line| line.is_empty() || line.starts_with("          "))
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

impl Fixture {
    fn tool(&self, path: &str, body: &str) {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o700)
            .open(self.0.join(path))
            .unwrap();
        writeln!(file, "#!/bin/bash\nset -eu\n{body}").unwrap();
    }

    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = env::temp_dir().canonicalize().unwrap().join(format!(
            "commit-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let f = Self(path);
        for dir in ["bin", "scripts/ci", "apps/admin/target/debug"] {
            fs::create_dir_all(f.0.join(dir)).unwrap();
        }
        for name in ["bash", "dirname", "grep", "mktemp", "rm"] {
            symlink(format!("/usr/bin/{name}"), f.0.join("bin").join(name)).unwrap();
        }
        fs::write(
            f.0.join(SCRIPT),
            include_bytes!("wait-for-deployed-main.sh"),
        )
        .unwrap();
        fs::write(f.0.join("trace"), "").unwrap();
        f.tool("bin/gh",r#"
[[ $# == 4 && $1 == api && $2 == repos/example/repository/commits/main && $3 == --jq && $4 == .sha ]] || exit 9
echo gh >> trace
printf '%s' "$TIP"
exit "$TIP_EXIT""#);
        f.tool(
            "bin/node",
            r#"
[[ $# == 9 && $1 == "$PWD/apps/admin/src/ci/assert-deployed.js" ]] || exit 9
[[ $2 == --url && $3 == "$URL" && $4 == --sha && $5 == "$WANTED" ]] || exit 9
[[ $6 == --timeout && $7 == 1 && $8 == --interval && $9 == 1 ]] || exit 9
body=$MATCH
if [[ -s trace ]]; then body=$LATER; fi
echo node >> trace
if (( CHECK )); then exit "$CHECK"; fi
echo "DEPLOYED: $WANTED"
if [[ ${EMIT_DEPLOYED_HEALTH:-} == 1 && $CAPTURE == yes ]]; then
    printf '%s' "$body" >&3
fi"#,
        );
        f.tool(
            "bin/curl",
            r#"
echo curl >> trace
printf '%s' "$LATER"
exit 9"#,
        );
        f.tool("apps/admin/target/debug/intake-readiness",r#"
echo intake >> trace
[[ $# == 4 && $1 == "$TMPDIR"/tmp.* && $2 == "$WANTED" && $3 == --require && $4 == contact ]] || exit 9
IFS= read -r -d '' body < "$1" && exit 9
[[ $body == "$MATCH" ]] || exit 9
echo INTAKE_CALLED
exit "$INTAKE""#);
        f
    }

    fn run(&self, args: &[&str], overrides: &[(&str, &str)], code: i32, trace: &str) -> String {
        let output = Command::new("/bin/bash")
            .env_clear()
            .current_dir(&self.0)
            .env("PATH", env::join_paths([self.0.join("bin")]).unwrap())
            .env("TMPDIR", &self.0)
            .env("GITHUB_WORKSPACE", &self.0)
            .envs([
                ("ADMIN_ORIGIN", ORIGIN),
                ("EXPECTED_SHA", SHA),
                ("WANTED", SHA),
                ("URL", HEALTH),
                ("TIMEOUT_SECONDS", "1"),
                ("INTERVAL_SECONDS", "1"),
                ("GITHUB_REPOSITORY", "example/repository"),
                ("CHECK", "0"),
                ("TIP", SHA),
                ("TIP_EXIT", "0"),
                ("INTAKE", "0"),
                ("CAPTURE", "yes"),
            ])
            .env(
                "MATCH",
                format!(r#"{{"buildSha":"{SHA}","intake":{{"contact":"configured"}}}}"#),
            )
            .env(
                "LATER",
                format!(r#"{{"buildSha":"{MOVED}","intake":{{}}}}"#),
            )
            .envs(overrides.iter().copied())
            .args(args)
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(code), "{stdout}{stderr}");
        assert_eq!(fs::read_to_string(self.0.join("trace")).unwrap(), trace);
        if args == [SCRIPT, HEALTH] {
            assert_eq!(
                stderr,
                format!("usage: {SCRIPT} <health-url> <expected-sha>\n")
            );
        } else {
            assert_eq!(stderr, "");
        }
        assert_eq!(
            stdout.contains("INTAKE_CALLED"),
            trace.ends_with("intake\n")
        );
        assert!(!fs::read_dir(&self.0).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .as_encoded_bytes()
                .starts_with(b"tmp.")
        }));
        stdout
    }
}

const LOOKUP: &str = "node\ngh\n";
const SERVED: &str = "node\nintake\n";
fn script(options: &[(&str, &str)], code: i32, trace: &str) -> String {
    Fixture::new().run(&[SCRIPT, HEALTH, SHA], options, code, trace)
}

fn workflow(options: &[(&str, &str)], code: i32, trace: &str) -> String {
    Fixture::new().run(&["-c", &step()], options, code, trace)
}

#[test]
fn served_without_lookup() {
    script(&[("TIP", ""), ("TIP_EXIT", "99")], 0, "node\n");
}
#[test]
fn unchanged_tip() {
    assert!(script(&[("CHECK", "1")], 1, LOOKUP).contains(&format!("main is still {SHA}")));
}
#[test]
fn moved_tip() {
    assert!(
        script(&[("CHECK", "1"), ("TIP", MOVED)], 3, LOOKUP)
            .contains(&format!("SUPERSEDED: main has moved to {MOVED}"))
    );
}
#[test]
fn unreadable_tip() {
    for (tip, status) in [("", "2"), ("", "0"), ("not-an-object-name", "0")] {
        let out = script(
            &[("CHECK", "1"), ("TIP", tip), ("TIP_EXIT", status)],
            1,
            LOOKUP,
        );
        assert!(out.contains("Supersession is unestablished"));
        assert!(out.contains(&format!(
            "Could not read the current tip of main (got: '{tip}')."
        )));
    }
}
#[test]
fn requires_sha() {
    Fixture::new().run(&[SCRIPT, HEALTH], &[], 1, "");
}

#[test]
fn confirmed() {
    workflow(&[("TIP", ""), ("TIP_EXIT", "99")], 0, SERVED);
}
#[test]
fn matching_capture_only() {
    let out = workflow(&[("INTAKE", "2")], 2, SERVED);
    assert_eq!(out, format!("DEPLOYED: {SHA}\nINTAKE_CALLED\n"));
}
#[test]
fn superseded_skips_intake() {
    let out = workflow(
        &[("CHECK", "1"), ("TIP", MOVED), ("INTAKE", "99")],
        0,
        LOOKUP,
    );
    assert!(out.contains(&format!("SUPERSEDED: main has moved to {MOVED}")));
}
#[test]
fn unchanged_fails() {
    workflow(&[("CHECK", "1")], 1, LOOKUP);
}
#[test]
fn failed_lookup_fails() {
    workflow(&[("CHECK", "1"), ("TIP", ""), ("TIP_EXIT", "2")], 1, LOOKUP);
}
#[test]
fn intake_status() {
    for code in [1, 2] {
        workflow(&[("INTAKE", &code.to_string())], code, SERVED);
    }
}
#[test]
fn missing_body() {
    let out = workflow(&[("CAPTURE", "no")], 22, "node\n");
    assert!(out.contains("The matching health response was not captured."));
}
#[test]
fn normalizes_origin() {
    workflow(
        &[
            ("ADMIN_ORIGIN", &format!("{ORIGIN}/")),
            ("TIP", ""),
            ("TIP_EXIT", "99"),
        ],
        0,
        SERVED,
    );
}
#[test]
fn absent_origin() {
    assert!(
        workflow(&[("ADMIN_ORIGIN", "")], 1, "")
            .contains("Missing repository secret: ADMIN_ORIGIN")
    );
}
#[test]
fn secret_reference() {
    assert!(WORKFLOW.contains("          ADMIN_ORIGIN: ${{ secrets.ADMIN_ORIGIN }}\n"));
    assert!(!WORKFLOW.contains("http://") && !WORKFLOW.contains("https://"));
}
#[test]
fn delegates() {
    let body = step();
    assert!(body.contains(r#"bash scripts/ci/wait-for-deployed-main.sh "${ADMIN_ORIGIN%/}/api/health" "$EXPECTED_SHA""#));
    assert!(body.contains(r#""$GITHUB_WORKSPACE/apps/admin/target/debug/intake-readiness""#));
    assert!(body.contains(r#""$health_file" "$EXPECTED_SHA" --require contact"#));
    assert!(!body.contains("assert-deployed.js") && !body.contains("gh api"));
}
