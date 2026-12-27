const WORKFLOW: &str = include_str!("../../.github/workflows/sbom.yml");

type Step = Vec<&'static str>;

fn section(lines: &[&'static str], key: &str) -> Step {
    let start = lines.iter().position(|line| *line == key).expect(key);
    let indent = key.len() - key.trim_start().len();
    lines[start + 1..]
        .iter()
        .copied()
        .take_while(|line| line.len() - line.trim_start().len() > indent)
        .collect()
}

fn steps() -> Vec<Step> {
    let lines: Step = WORKFLOW
        .lines()
        .map(|line| {
            line.split_once(" #")
                .map_or(line, |(code, _)| code)
                .trim_end()
        })
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let jobs = section(&lines, "jobs:");
    let report = section(&jobs, "  sbom:");
    let mut steps: Vec<Step> = Vec::new();
    for line in section(&report, "    steps:") {
        if let Some(first) = line.strip_prefix("      - ") {
            steps.push(vec![first]);
        } else {
            steps
                .last_mut()
                .unwrap()
                .push(line.strip_prefix("        ").unwrap());
        }
    }
    steps
}

fn run(steps: &[Step], command: &str) -> usize {
    let mut matches = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| step.contains(&command));
    let (index, step) = matches.next().expect(command);
    assert!(matches.next().is_none(), "repeated {command}");
    assert!(step[0].starts_with("name: "));
    assert_eq!(step[1], "run: |");
    index
}

const BUILD: &str = "  pnpm --filter admin run build";
const INSTALL: &str = "  pnpm install --frozen-lockfile --prod --ignore-scripts";
const GENERATE: &str = "  bash scripts/ci/sbom.sh";

#[test]
fn checks_the_packaged_build_without_rebuilding_before_reports() {
    let steps = steps();
    let build = run(&steps, BUILD);
    let install = run(&steps, INSTALL);
    let generate = run(&steps, GENERATE);
    assert_eq!(install, build + 1);
    assert_eq!(generate, install + 1);
    assert_eq!(
        &steps[build][2..],
        [
            "  set -euo pipefail",
            "  pnpm install --frozen-lockfile",
            BUILD,
            "  cd apps/admin",
            "  sha256sum target/packaged/libsuperadmin.so native/index.node .next/server/superadmin.node",
            "  cmp target/packaged/libsuperadmin.so native/index.node",
            "  cmp native/index.node .next/server/superadmin.node",
            r#"  cargo run --locked --bin check-package -- "$(command -v node)" --routes"#,
        ]
    );
    assert_eq!(steps[generate][2], GENERATE);
}

#[test]
fn reports_use_an_isolated_production_install_at_head() {
    let steps = steps();
    let install = run(&steps, INSTALL);
    assert_eq!(
        &steps[install][2..],
        [
            "  set -euo pipefail",
            r#"  production=$(mktemp -d "$RUNNER_TEMP/catalog.XXXXXXXX")"#,
            r#"  git archive HEAD | tar -x -C "$production""#,
            r#"  cd "$production""#,
            INSTALL,
            r#"  echo "SBOM_PRODUCTION_ROOT=$production" >> "$GITHUB_ENV""#,
        ]
    );
    assert!(install < run(&steps, GENERATE));
}

#[test]
fn uploads_both_native_formats_with_the_inventory_and_requires_files() {
    let steps = steps();
    let generate = run(&steps, GENERATE);
    assert_eq!(
        &steps[generate][2..],
        [
            GENERATE,
            "  cp apps/admin/.next/server/superadmin.native.{cdx,spdx}.json security/sbom/",
        ]
    );
    let upload = &steps[generate + 1];
    assert!(upload[0].starts_with("uses: actions/upload-artifact@"));
    assert_eq!(upload[1], "with:");
    let inputs = section(upload, "with:");
    assert!(inputs.contains(&"  name: sbom-${{ github.sha }}"));
    assert!(inputs.contains(&"  path: security/sbom/"));
    assert!(inputs.contains(&"  if-no-files-found: error"));
    assert_eq!(inputs.len() + 2, upload.len());
}
