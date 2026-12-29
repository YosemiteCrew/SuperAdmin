use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    process::{self, Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const WORKFLOW: &str = include_str!("../../.github/workflows/admin-e2e.yml");
const WAIT_SCRIPT: &str = include_str!("wait-for-deployed-main.sh");
const MAIN: &str = "github.ref == 'refs/heads/main' && (github.event_name == 'push' || github.event_name == 'workflow_dispatch')";
const SECRET: &str = "${{ secrets.ADMIN_ORIGIN }}";
const ORIGIN: &str = "https://admin.example.test";
const SHA: &str = "cccccccccccccccccccccccccccccccccccccccc";
const MOVED: &str = "dddddddddddddddddddddddddddddddddddddddd";
const CHECK: &str = "Fail early if the deployed leg is unprovisioned";
const WAIT: &str = "Wait for the deployed panel to serve this commit";
const LOCAL: &str = "Run specs against the local build";
const SPECS: &str = "Run specs against the deployed panel";
const RESULT: &str = "Fail unless every leg actually ran and passed";

fn job(id: &str) -> Vec<&'static str> {
    let header = format!("  {id}:");
    let mut lines = WORKFLOW.lines();
    assert!(lines.any(|line| line == header), "missing job {id}");
    lines
        .take_while(|s| s.trim().is_empty() || s.starts_with("   "))
        .collect()
}

fn step(name: &str) -> (usize, Vec<&'static str>) {
    let lines = job(match name {
        RESULT => "admin-e2e-required",
        LOCAL => "local",
        _ => "deployed",
    });
    let header = format!("      - name: {name}");
    let start = lines
        .iter()
        .position(|&s| s == header)
        .expect("missing step");
    let block = lines
        .into_iter()
        .skip(start + 1)
        .take_while(|s| s.trim().is_empty() || s.starts_with("        "))
        .collect();
    (start, block)
}

fn field<'a>(lines: &[&'a str], key: &str, indent: usize) -> &'a str {
    let prefix = format!("{}{key}: ", " ".repeat(indent));
    lines
        .iter()
        .find_map(|s| s.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn body(name: &str) -> String {
    let mut lines = step(name).1.into_iter();
    assert!(lines.any(|s| s == "        run: |"));
    lines
        .map(|s| s.strip_prefix("          ").unwrap_or(s))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn deployed_condition_and_concurrency() {
    let deployed = job("deployed");
    assert_eq!(field(&deployed, "if", 4), MAIN);
    assert!(
        field(&deployed, "timeout-minutes", 4)
            .parse::<u32>()
            .unwrap()
            > 0
    );
    assert!(
        WORKFLOW.contains("\n  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n")
    );
}

#[test]
fn origin_bindings() {
    assert_eq!(field(&step(CHECK).1, "ADMIN_ORIGIN", 10), SECRET);
    assert_eq!(field(&step(WAIT).1, "ADMIN_ORIGIN", 10), SECRET);
    assert_eq!(field(&step(SPECS).1, "E2E_BASE_URL", 10), SECRET);
    assert!(
        !job("deployed")
            .iter()
            .any(|s| s.contains("https://") || s.contains("http://"))
    );
}

#[test]
fn wait_before_specs() {
    let (i, wait) = step(WAIT);
    let (j, specs) = step(SPECS);
    assert!(i < j);
    assert_eq!(field(&wait, "EXPECTED_SHA", 10), "${{ github.sha }}");
    assert!(field(&wait, "timeout-minutes", 8).parse::<u32>().unwrap() > 0);
    let run = body(WAIT);
    assert!(run.contains("bash scripts/ci/wait-for-deployed-main.sh"));
    assert!(run.contains(r#""${ADMIN_ORIGIN%/}/api/health" "$EXPECTED_SHA""#));
    let id = field(&wait, "id", 8);
    assert!(!id.is_empty());
    assert_eq!(
        field(&specs, "if", 8),
        format!("steps.{id}.outputs.served == 'true'")
    );
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = env::temp_dir().canonicalize().unwrap().join(format!(
            "admin-e2e-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let fixture = Self(root);
        fs::create_dir(fixture.0.join("bin")).unwrap();
        fs::create_dir_all(fixture.0.join("scripts/ci")).unwrap();
        fixture.write("scripts/ci/wait-for-deployed-main.sh", WAIT_SCRIPT);
        fixture.write("github-output", "");
        for (name, path) in [
            ("bash", "/bin/bash"),
            ("dirname", "/usr/bin/dirname"),
            ("grep", "/usr/bin/grep"),
        ] {
            fixture.write(
                &format!("bin/{name}"),
                &format!("#!/bin/bash\nexec {path} \"$@\"\n"),
            );
        }
        fixture.write(
            "bin/node",
            r#"#!/bin/bash
set -eu
echo node >>calls
[[ $# == 9 && $1 == "$PWD/apps/admin/src/ci/assert-deployed.js" ]] || exit 9
[[ $2 == --url && $3 == "$STUB_URL" && $4 == --sha && $5 == "$STUB_SHA" ]] || exit 8
[[ $6 == --timeout && $7 == 1 && $8 == --interval && $9 == 1 ]] || exit 7
echo checked >>calls
exit "$CHECK_EXIT"
"#,
        );
        fixture.write("bin/gh",r#"#!/bin/bash
set -eu
[[ $# == 4 && $1 == api && $2 == repos/example/repository/commits/main && $3 == --jq && $4 == .sha ]] || exit 9
echo gh >>calls
printf '%s' "$TIP_OUTPUT"
"#);
        fixture
    }
    fn write(&self, name: &str, text: &str) {
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o700)
            .open(self.0.join(name))
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    fn run(&self, name: &str, inputs: &[(&str, &str)]) -> Output {
        assert!(matches!(name, CHECK | WAIT | RESULT | LOCAL));
        let output = Command::new("/bin/bash")
            .env_clear()
            .current_dir(&self.0)
            .env("PATH", env::join_paths([self.0.join("bin")]).unwrap())
            .env("NODE_ENV", "test")
            .envs(inputs.iter().copied())
            .args(["-c", &body(name)])
            .output()
            .unwrap();
        assert!(output.stderr.is_empty(), "unexpected shell diagnostic");
        output
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn browser_case(failure: &str) -> (Output, String) {
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("apps/admin")).unwrap();
    f.write("bin/cargo", r#"#!/bin/bash
set -eu
[[ "$PWD" == "$ROOT/apps/admin" && "$*" == "run --locked --quiet --bin sbom -- --verify-package" ]] || exit 9
echo verify >> "$ROOT/calls"
if [[ -f "$ROOT/ran" ]]; then
    [[ "$FAIL" != after ]] || exit 6
else
    [[ "$FAIL" != before ]] || exit 5
fi
"#);
    f.write("bin/sha256sum", r#"#!/bin/bash
set -eu
[[ "$PWD" == "$ROOT/apps/admin" && "$*" == "target/packaged/libsuperadmin.so native/index.node .next/server/superadmin.node .next/BUILD_ID" ]] || exit 9
echo digest >> "$ROOT/calls"
case "$FAIL" in
    checksum) exit 7 ;;
    empty) exit 0 ;;
    replaced) if [[ -f "$ROOT/ran" ]]; then echo changed; exit 0; fi ;;
esac
for file in "$@"; do printf '%064d  %s\n' 1 "$file"; done
"#);
    f.write("bin/pnpm", r#"#!/bin/bash
set -eu
[[ "$PWD" == "$ROOT" && "$*" == "--filter admin exec playwright test --project=chromium" ]] || exit 9
echo browser >> calls
echo yes > ran
[[ "$FAIL" != browser ]] || exit 4
"#);
    let inputs = [
        ("GITHUB_SHA", SHA),
        ("ROOT", f.0.to_str().unwrap()),
        ("FAIL", failure),
    ];
    let result = f.run(LOCAL, &inputs);
    (result, fs::read_to_string(f.0.join("calls")).unwrap())
}

#[test]
fn identifies_the_package_on_both_sides_of_the_browser_run() {
    let build = job("local")
        .iter()
        .position(|&s| s == "      - run: pnpm --filter admin run build")
        .unwrap();
    assert!(build < step(LOCAL).0);
    let (result, calls) = browser_case("");
    assert!(result.status.success());
    assert_eq!(calls, "verify\ndigest\nbrowser\nverify\ndigest\n");
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        stdout.lines().next(),
        Some(format!("Browser build {SHA}").as_str())
    );
    assert_eq!(stdout.lines().count(), 5);
    assert!(stdout.contains(&format!("{:064}  .next/server/superadmin.node\n", 1)));
}

#[test]
fn incomplete_or_replaced_browser_builds_have_no_receipt() {
    for (failure, code) in [
        ("before", 5),
        ("checksum", 7),
        ("browser", 4),
        ("after", 6),
        ("empty", 1),
        ("replaced", 1),
    ] {
        let (result, calls) = browser_case(failure);
        assert_eq!(result.status.code(), Some(code), "{failure}");
        assert!(result.stdout.is_empty(), "{failure}");
        assert_eq!(
            calls.contains("browser"),
            matches!(failure, "browser" | "after" | "replaced"),
            "{failure}"
        );
    }
}

#[test]
fn preflight() {
    let mut inputs = [
        ("ADMIN_ORIGIN", ORIGIN),
        ("SA_EDGE_GATE_CREDENTIALS", "placeholder"),
        ("SA_E2E_EMAIL", "fixture@example.test"),
        ("SA_E2E_PASSWORD", "placeholder"),
        ("SA_E2E_TOTP_SECRET", "placeholder"),
    ];
    let f = Fixture::new();
    assert_eq!(f.run(CHECK, &inputs).status.code(), Some(0));
    for i in 0..inputs.len() {
        let (key, value) = inputs[i];
        inputs[i].1 = "";
        let result = f.run(CHECK, &inputs);
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(result.stdout)
                .unwrap()
                .lines()
                .next()
                .unwrap(),
            format!("Missing repository secrets: {key}")
        );
        inputs[i].1 = value;
    }
}

fn wait(origin: &str, exit: &str, tip: &str, expected: i32, output: &str) {
    let f = Fixture::new();
    let result = f.run(
        WAIT,
        &[
            ("ADMIN_ORIGIN", origin),
            ("EXPECTED_SHA", SHA),
            ("STUB_SHA", SHA),
            ("STUB_URL", &format!("{ORIGIN}/api/health")),
            ("CHECK_EXIT", exit),
            ("TIP_OUTPUT", tip),
            ("GITHUB_REPOSITORY", "example/repository"),
            ("GITHUB_OUTPUT", "github-output"),
            ("TIMEOUT_SECONDS", "1"),
            ("INTERVAL_SECONDS", "1"),
        ],
    );
    assert_eq!(result.status.code(), Some(expected));
    assert_eq!(
        fs::read_to_string(f.0.join("github-output")).unwrap(),
        output
    );
    assert_eq!(
        fs::read_to_string(f.0.join("calls")).unwrap(),
        if exit == "0" {
            "node\nchecked\n"
        } else {
            "node\nchecked\ngh\n"
        }
    );
}

#[test]
fn served() {
    wait(ORIGIN, "0", "", 0, "served=true\n");
    wait(&format!("{ORIGIN}/"), "0", "", 0, "served=true\n");
}

#[test]
fn superseded() {
    wait(ORIGIN, "1", MOVED, 0, "");
}

#[test]
fn unserved() {
    for tip in [SHA, ""] {
        wait(ORIGIN, "1", tip, 1, "");
    }
}

#[test]
fn aggregate_inputs() {
    let aggregate = step(RESULT).1;
    assert_eq!(
        field(&aggregate, "CHANGES", 10),
        "${{ needs.changes.result }}"
    );
    assert_eq!(
        field(&aggregate, "DEPLOYED_EXPECTED", 10),
        format!("${{{{ {MAIN} }}}}")
    );
    assert!(!body(RESULT).contains("${{"));
}

const BAD: [&str; 3] = ["failure", "cancelled", "skipped"];
fn verdict(changes: &str, needed: &str, local: &str, deployed: &str, main: bool) -> i32 {
    Fixture::new()
        .run(
            RESULT,
            &[
                ("CHANGES", changes),
                ("NEEDED", needed),
                ("LOCAL", local),
                ("DEPLOYED", deployed),
                ("DEPLOYED_EXPECTED", if main { "true" } else { "false" }),
            ],
        )
        .status
        .code()
        .unwrap()
}

#[test]
fn change_detection() {
    for state in BAD {
        for needed in ["false", "true", ""] {
            assert_eq!(verdict(state, needed, "skipped", "success", false), 1);
        }
    }
    assert_eq!(verdict("success", "", "skipped", "skipped", false), 1);
    assert_eq!(verdict("success", "false", "skipped", "skipped", false), 0);
}

#[test]
fn dev_results() {
    for local in BAD {
        assert_eq!(verdict("success", "true", local, "skipped", false), 1);
    }
    assert_eq!(verdict("success", "true", "success", "skipped", false), 0);
}

#[test]
fn main_results() {
    for deployed in BAD {
        assert_eq!(verdict("success", "true", "success", deployed, true), 1);
    }
    assert_eq!(verdict("success", "true", "success", "success", true), 0);
}
