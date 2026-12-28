const RELEASE: &str = include_str!("../../amplify.yml");
const CI: &str = include_str!("../../.github/workflows/ci-affected.yaml");
const TOOLCHAIN: &str = include_str!("../../apps/admin/rust-toolchain.toml");

const BUILD: &str = "- (cd ../.. && pnpm run build --filter admin)";
const PROBE: &str =
    r#"echo "OK: the built artifact reached Postgres through the pg driver adapter""#;
const MAIN: &str = r#"if [ "$AWS_BRANCH" = "main" ]; then"#;
const MIGRATION: &str = "(cd ../.. && pnpm run migrate:deploy)";
const PACKAGE: &str = r#"cargo run --locked --bin check-package -- "$(command -v node)" --routes"#;

fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

fn unique(lines: &[&str], label: &str, matches: impl Fn(&str) -> bool) -> usize {
    let mut found = lines.iter().enumerate().filter(|(_, line)| matches(line));
    let (index, _) = found.next().unwrap_or_else(|| panic!("missing {label}"));
    assert!(found.next().is_none(), "duplicate {label}");
    index
}

fn position(lines: &[&str], command: &str) -> usize {
    unique(lines, command, |line| line == command)
}

#[test]
fn runtime_allowlist() {
    let release = lines(RELEASE);
    let prefix = "env | grep -E '^(";
    let index = unique(&release, "runtime allowlist", |line| {
        line.contains(prefix) && line.contains(".env.production")
    });
    let fields = release[index]
        .strip_prefix(prefix)
        .unwrap()
        .strip_suffix(")=' >> .env.production || true")
        .expect("expected an anchored runtime allowlist");
    assert!(
        fields.split('|').any(|name| name == "TYPE_SAFE_API_KEY"),
        "missing TypeSafe field in runtime allowlist"
    );
}

#[test]
fn build_and_probe_before_migration() {
    let release = lines(RELEASE);
    let build = position(&release, BUILD);
    let probe = position(&release, PROBE);
    let migration = position(&release, MIGRATION);
    assert!(build < probe, "build must precede health probe");
    assert!(probe < migration, "health probe must precede migration");
}

#[test]
fn migration_only_on_main() {
    let release = lines(RELEASE);
    let guard = position(&release, MAIN);
    let migration = position(&release, MIGRATION);
    assert!(guard < migration, "main guard must precede migration");
    for line in &release[guard + 1..migration] {
        let keyword = line.split([' ', '\t', ';']).next().unwrap();
        assert!(
            !matches!(keyword, "else" | "elif" | "fi"),
            "main guard ended before migration"
        );
    }
}

#[test]
fn pinned_compiler_before_build() {
    let settings = lines(TOOLCHAIN);
    let channel = unique(&settings, "compiler channel", |line| {
        line.starts_with("channel = ")
    });
    let pin = settings[channel]
        .strip_prefix("channel = \"")
        .and_then(|s| s.strip_suffix('"'))
        .expect("expected a quoted compiler version");
    let parts: Vec<_> = pin.split('.').collect();
    assert_eq!(parts.len(), 3, "expected major.minor.patch");
    assert!(
        parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
        "compiler version must be numeric"
    );

    let release = lines(RELEASE);
    let export = unique(&release, "toolchain selection", |line| {
        line.starts_with("export RUSTUP_TOOLCHAIN=")
    });
    assert!(
        release[export] == format!("export RUSTUP_TOOLCHAIN={pin}"),
        "compiler pin mismatch"
    );
    let install = unique(&release, "toolchain installation", |line| {
        line.starts_with("rustup toolchain install ")
    });
    assert!(
        release[install].starts_with(r#"rustup toolchain install "$RUSTUP_TOOLCHAIN" "#),
        "install the selected toolchain"
    );
    assert!(
        export < install,
        "select pinned compiler before installing it"
    );
    let first_build = release
        .iter()
        .position(|line| line.contains("pnpm run build"))
        .expect("missing build");
    assert!(install < first_build, "install compiler before building");
}

#[test]
fn verify_installer_before_use() {
    let release = lines(RELEASE);
    let check = position(
        &release,
        r#"echo "$digest  rustup-init" | sha256sum --check"#,
    );
    let init = unique(&release, "rustup-init invocation", |line| {
        line.starts_with("./rustup-init -y ")
    });
    assert!(check < init, "verify installer digest before execution");
}

#[test]
fn release_package_before_startup() {
    let release = lines(RELEASE);
    let build = position(&release, BUILD);
    let reports = position(
        &release,
        "- cargo run --locked --bin sbom -- --verify-package",
    );
    let gate = position(&release, &format!("- {PACKAGE}"));
    let start = unique(&release, "server startup", |line| {
        line.starts_with(r#"node "$NEXT_BIN" start "#)
    });
    assert!(build < reports, "verify dependency reports after build");
    assert!(
        reports < gate,
        "verify dependency reports before checking routes"
    );
    assert!(gate < start, "check release package before startup");
}

#[test]
fn ci_package_after_build() {
    let ci: Vec<_> = CI
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    let build = position(&ci, "        run: pnpm run build --filter admin");
    let build_step = position(&ci, "      - name: Build");
    assert_eq!(build_step + 1, build, "expected admin build in Build step");
    let step = position(
        &ci,
        "      - name: Check packaged submissions and downloads",
    );
    assert!(build < step, "check CI package after build");
    let body: Vec<_> = ci[step + 1..]
        .iter()
        .copied()
        .take_while(|line| line.starts_with("        "))
        .collect();
    assert_eq!(
        body,
        [
            "        working-directory: apps/admin",
            "        run: |",
            "          sha256sum target/packaged/libsuperadmin.so native/index.node .next/server/superadmin.node",
            "          cmp target/packaged/libsuperadmin.so native/index.node",
            "          cmp native/index.node .next/server/superadmin.node",
            &format!("          {PACKAGE}"),
        ],
        "expected digests, both binary comparisons and the routes check in one CI step"
    );
}

#[test]
fn every_behavior_partition_is_required() {
    let parts = CI.split_once("\n  behavior:\n").unwrap().1;
    let (behavior, summary) = parts.split_once("\n  ci:\n").unwrap();
    let steps = lines(behavior);
    for expected in [
        "if: github.event_name == 'pull_request'",
        "fail-fast: false",
        "max-parallel: 2",
        "part: ['0/4', '1/4', '2/4', '3/4', 'server']",
        "PART: ${{ matrix.part }}",
        "options=(--no-shuffle --jobs 2 --jobserver-tasks 2 --cargo-arg=--locked)",
        "options+=(--file 'src/*.rs')",
        r#"options+=(--shard "$PART" --sharding round-robin"#,
        "--file src/audit/labels.rs --file src/audit/read.rs",
        "--file src/avatars.rs --file src/query.rs)",
        r#"expected=$(cargo mutants "${options[@]}" --list | wc -l)"#,
        r#"test "$expected" -gt 0"#,
        r#"cargo mutants "${options[@]}" --output "$RUNNER_TEMP""#,
    ] {
        position(&steps, expected);
    }
    let checks = lines(summary);
    for expected in [
        "name: Lint + Type-check + Test + Build",
        "if: always()",
        "needs: [application, behavior]",
        "APPLICATION: ${{ needs.application.result }}",
        "BEHAVIOR: ${{ needs.behavior.result }}",
    ] {
        position(&checks, expected);
    }
    assert!(!parts.contains("continue-on-error"));
}

#[test]
fn each_partition_reports_all_expected_cases() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let report = CI.split_once(r#"jq -ser --argjson expected "$expected" --arg part "$PART" --arg sha "$GITHUB_SHA" '"#)
        .unwrap().1.split_once(r#"' "$RUNNER_TEMP/mutants.out/outcomes.json" | tee -a "$GITHUB_STEP_SUMMARY""#).unwrap().0;
    let check = |input: &str| {
        let mut child = Command::new("jq")
            .env_clear()
            .args([
                "-ser",
                "--argjson",
                "expected",
                "3",
                "--arg",
                "part",
                "2/4",
                "--arg",
                "sha",
                "commit",
                report,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let complete = r#"{"total_mutants":3,"caught":2,"unviable":1,"missed":0,"timeout":0}"#;
    let result = check(complete);
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stdout).unwrap().trim(),
        "2/4 at commit — 2 caught, 1 unviable, 3 expected"
    );
    for invalid in [
        String::new(),
        complete.repeat(2),
        complete
            .replace("caught\":2", "caught\":2.5")
            .replace("unviable\":1", "unviable\":0.5"),
        complete.replace("caught\":2", "caught\":\"2\""),
        complete.replace("unviable\":1", "unviable\":null"),
        complete.replace("mutants\":3", "mutants\":4"),
        complete.replace("caught\":2", "caught\":1"),
        complete.replace("missed\":0", "missed\":1"),
        complete.replace("timeout\":0", "timeout\":1"),
        complete
            .replace("caught\":2", "caught\":0")
            .replace("unviable\":1", "unviable\":3"),
        complete
            .replace("caught\":2", "caught\":4")
            .replace("unviable\":1", "unviable\":-1"),
    ] {
        assert!(!check(&invalid).status.success(), "accepted {invalid}");
    }
}

#[test]
fn complete_results_are_needed_on_every_event() {
    let summary = CI.split_once("\n  ci:\n").unwrap().1;
    let script = summary.split_once("        run: |\n").unwrap().1;
    let results = ["success", "failure", "skipped", "cancelled", ""];
    for event in ["pull_request", "push", "unknown"] {
        for app in results {
            for behavior in results {
                let allowed = app == "success"
                    && matches!(
                        (event, behavior),
                        ("pull_request", "success") | ("push", "skipped")
                    );
                let status = std::process::Command::new("/bin/bash")
                    .env_clear()
                    .env("GITHUB_EVENT_NAME", event)
                    .env("APPLICATION", app)
                    .env("BEHAVIOR", behavior)
                    .args(["--noprofile", "--norc", "-c", script])
                    .status()
                    .unwrap();
                assert_eq!(status.success(), allowed, "{event} {app} {behavior}");
            }
        }
    }
}

#[test]
fn the_service_must_read_the_saved_revocations() {
    let check = CI
        .split_once("      - name: Check standalone HTTP service\n")
        .unwrap()
        .1
        .split_once("\n      - name: ")
        .unwrap()
        .0;
    let steps = lines(check);
    let fail = position(&steps, "set -euo pipefail");
    let test = position(
        &steps,
        r#"cargo test --locked -- --color never | tee "$RUNNER_TEMP/service-tests""#,
    );
    assert!(fail < test);
    assert_eq!(
        &steps[test + 1..],
        [
            "scenario=the_service_reads_only_revoked_ids_in_order_over_verified_tls",
            r#"test "$(grep -Fxc "test $scenario ... ok" "$RUNNER_TEMP/service-tests")" = 1"#,
        ]
    );
}
