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
